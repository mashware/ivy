use super::super::bar_tests::{area, integrated, painted, texts};
use super::*;
use crate::settings::{BarItems, Settings};

fn source(now: i64, used: Option<f64>, expired: bool) -> Source {
    Source::Read(super::super::Reading {
        observed_at: now,
        windows: vec![super::super::Named {
            name: "Session".into(),
            length: FIVE_HOURS,
            extra: false,
            window: super::super::Allowance {
                used,
                resets_at: Some(now + 3600),
                expired,
            },
        }],
        ..Default::default()
    })
}
#[test]
fn configured_items_transform_known_percentages_keep_urgency_and_size_stable() {
    let (mut window, ctx) = integrated();
    let screen = area(1800.0);
    let now = chrono::Utc::now().timestamp();
    let settings = crate::settings::interpret("usage.bar.items=codex_5h\nusage.bar.percent=left\n")
        .unwrap()
        .0;
    settings.apply_to(&mut window);
    for (used, label, expected) in [
        (38.0, "62% left", Tone::Normal),
        (79.6, "20% left", Tone::Normal),
        (82.0, "18% left", Tone::Amber),
        (100.0, "0% left", Tone::Red),
    ] {
        window.usage.chip.forced = Some((Source::Off, source(now, Some(used), false)));
        let mut shapes = Vec::new();
        for _ in 0..3 {
            shapes = painted(&mut window, &ctx, screen, vec![]);
        }
        assert!(
            texts(&shapes).iter().any(|text| text == label),
            "{:?}",
            texts(&shapes)
        );
        let items = selected(
            &Source::Off,
            &source(now, Some(used), false),
            now,
            &chrono::Utc,
            settings.usage,
            false,
        );
        assert_eq!(items[0].tone, expected);
    }
    let slot = window.usage.chip.slot();
    window.usage.chip.forced = Some((Source::Off, source(now, Some(11.0), false)));
    painted(&mut window, &ctx, screen, vec![]);
    assert_eq!(slot, window.usage.chip.slot());
    for unknown in [source(now, None, false), source(now, Some(42.0), true)] {
        let item = selected(
            &Source::Off,
            &unknown,
            now,
            &chrono::Utc,
            settings.usage,
            false,
        );
        assert_eq!(item[0].value, "—");
    }
    let none = crate::settings::interpret("usage.bar.items=none\n")
        .unwrap()
        .0;
    none.apply_to(&mut window);
    let shapes = painted(&mut window, &ctx, screen, vec![]);
    assert_eq!(window.usage.chip.slot(), 0.0);
    assert!(!texts(&shapes).iter().any(|s| s.contains("% left")));
    let saved = crate::settings::interpret("usage.bar.items=codex_5h\nusage.bar.percent=left\n")
        .unwrap()
        .0;
    saved.apply_to(&mut window);
    assert_eq!(window.usage.preferences, settings.usage);
}
#[test]
fn reset_and_dot_choices_are_independent_and_do_not_grant_provider_demand() {
    let now = 1_800_000_000;
    let claude = source(now, Some(38.0), false);
    let mut preferences = Usage {
        bar_items: BarItems::parse("reset").unwrap(),
        ..Default::default()
    };
    let item = selected(&claude, &Source::Off, now, &chrono::Utc, preferences, false);
    assert_eq!(item.len(), 1);
    assert_eq!(item[0].label, "");
    assert_eq!(
        item[0].value,
        super::super::clock(now + 3600, now, &chrono::Utc).unwrap()
    );
    assert_eq!(demand(preferences), [true, false]);
    let dot = Usage {
        bar_items: BarItems::parse("agent_dot").unwrap(),
        ..Default::default()
    };
    assert!(selected(&claude, &Source::Off, now, &chrono::Utc, dot, false).is_empty());
    assert_eq!(demand(dot), [false, false]);
    preferences.bar_items = BarItems::parse("claude_5h").unwrap();
    let no_dot = selected(&claude, &Source::Off, now, &chrono::Utc, preferences, true);
    let width_without = width(&no_dot, preferences, &mut |s| s.len() as f32);
    preferences.bar_items.set(BarItem::AgentDot, true);
    let width_with = width(&no_dot, preferences, &mut |s| s.len() as f32);
    assert_eq!(
        width_with - width_without,
        super::super::DOT + super::super::DOT_GAP
    );
    let mut panel = super::super::summary::describe(Agent::Claude, &claude, now, &chrono::Utc);
    summary(&mut panel, PercentMode::Left);
    let super::super::summary::Body::Windows(rows) = panel.body else {
        panic!("windows");
    };
    assert_eq!(rows[0].used_text, "62% left");
    assert_eq!(rows[0].used, Some(38.0));
    assert_eq!(Settings::default().usage, Usage::default());
}
