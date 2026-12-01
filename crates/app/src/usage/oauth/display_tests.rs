#![cfg(test)]

use super::super::chip::{Agent, Allowance, FIVE_HOURS, Named, Reading};
use super::Problem;
use crate::Window;
use eframe::egui::{self, Color32, Rect};

#[derive(Debug)]
struct Text {
    value: String,
    rect: Rect,
    color: Color32,
    clip: Rect,
}

fn texts(shapes: &[egui::epaint::ClippedShape]) -> Vec<Text> {
    fn collect(shape: &egui::Shape, clip: Rect, out: &mut Vec<Text>) {
        match shape {
            egui::Shape::Vec(shapes) => {
                for shape in shapes {
                    collect(shape, clip, out);
                }
            }
            egui::Shape::Text(text) => {
                let rect = Rect::from_min_size(text.pos, text.galley.size());
                if clip.intersects(rect) {
                    out.push(Text {
                        value: text.galley.text().into(),
                        rect: rect.intersect(clip),
                        clip,
                        color: text
                            .override_text_color
                            .unwrap_or(text.galley.job.sections[0].format.color)
                            .gamma_multiply(text.opacity_factor),
                    });
                }
            }
            _ => {}
        }
    }
    let mut out = Vec::new();
    for shape in shapes {
        collect(&shape.shape, shape.clip_rect, &mut out);
    }
    out
}

fn area() -> Rect {
    Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1400.0, 900.0))
}

fn paint(window: &mut Window, ctx: &egui::Context, events: Vec<egui::Event>) -> Vec<Text> {
    let mut frame = eframe::Frame::_new_kittest();
    eframe::App::logic(window, ctx, &mut frame);
    let mut output = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(area()),
            events,
            ..Default::default()
        },
        |ui| eframe::App::ui(window, ui, &mut frame),
    );
    output.textures_delta.clear();
    texts(&output.shapes)
}

fn settled(window: &mut Window, ctx: &egui::Context) -> Vec<Text> {
    paint(window, ctx, vec![]);
    paint(window, ctx, vec![])
}

fn fixture() -> (Window, egui::Context, i64) {
    let mut window = crate::tests::window_of_tabs([["sleep 30", "sleep 30"]]);
    window.chrome.enable();
    window.headers = window.headers.integrated(true);
    let now = chrono::Utc::now().timestamp();
    window.usage.epoch_override = Some(now);
    (window, egui::Context::default(), now)
}

fn open_summary(window: &mut Window, ctx: &egui::Context) -> Vec<Text> {
    let slot = crate::chrome::strip(window, area()).chip.unwrap();
    let at = crate::usage::chip_rect(&window.usage, slot).center();
    for pressed in [true, false] {
        paint(
            window,
            ctx,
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
    settled(window, ctx)
}

fn open_allowances(window: &mut Window, ctx: &egui::Context) {
    window.usage.open_for_test();
    let painted = settled(window, ctx);
    let at = find(&painted, "Allowances", area()).rect.center();
    for pressed in [true, false] {
        paint(
            window,
            ctx,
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

fn reading(now: i64, used: f64) -> Reading {
    Reading {
        observed_at: now - 120,
        windows: vec![Named {
            name: "5-hour session".into(),
            length: FIVE_HOURS,
            extra: false,
            window: Allowance {
                used: Some(used),
                resets_at: Some(now + 60),
                expired: false,
            },
        }],
        plan: Some("Fixture selected account".into()),
        ..Reading::default()
    }
}

fn find<'a>(painted: &'a [Text], wanted: &str, within: Rect) -> &'a Text {
    painted
        .iter()
        .find(|text| text.value == wanted && within.contains(text.rect.center()))
        .unwrap_or_else(|| panic!("{wanted:?} missing in {within:?}: {painted:?}"))
}

fn roles_for_chip(ctx: &egui::Context, window: &Window) -> Color32 {
    crate::ui::style::roles(ctx, &window.theme).tx
}

fn no_text(painted: &[Text], fragment: &str) {
    assert!(
        painted.iter().all(|text| !text.value.contains(fragment)),
        "unexpected {fragment:?}: {painted:?}"
    );
}

#[test]
fn cached_oauth_reset_changes_the_actual_chip_summary_and_full_modal_at_the_deadline() {
    let (mut window, ctx, now) = fixture();
    window.usage.oauth.codex.fixture_reading(reading(now, 42.0));
    let before = settled(&mut window, &ctx);
    let slot = crate::chrome::strip(&window, area()).chip.unwrap();
    let roles = crate::ui::style::roles(&ctx, &window.theme);
    assert_eq!(find(&before, "42%", slot).color, roles.tx);

    let summary = open_summary(&mut window, &ctx);
    let bounds = crate::usage::chip_summary(&window.usage).unwrap();
    assert_eq!(find(&summary, "42% used", bounds).color, roles.tx);
    assert!(
        find(&summary, "Updated 2m ago", bounds).rect.top()
            < find(&summary, "42% used", bounds).rect.top()
    );

    crate::usage::close_summary(&mut window.usage);
    open_allowances(&mut window, &ctx);
    let initial_modal = settled(&mut window, &ctx);
    let below_bar = Rect::from_min_max(egui::pos2(0.0, slot.bottom()), area().max);
    assert_eq!(
        find(&initial_modal, "58% left · 42% used", below_bar).color,
        Color32::from_rgb(0x4a, 0xc2, 0x6b)
    );
    window.usage.close(&ctx);
    settled(&mut window, &ctx);
    open_summary(&mut window, &ctx);

    for epoch in [now + 60, now + 61] {
        window.usage.epoch_override = Some(epoch);
        let expired = settled(&mut window, &ctx);
        let slot = crate::chrome::strip(&window, area()).chip.unwrap();
        assert_eq!(find(&expired, "—", slot).color, roles.tx3);
        no_text(&expired, "42%");
        let summary = crate::usage::chip_summary(&window.usage).unwrap();
        assert_eq!(
            find(&expired, "Reset, not read since", summary).color,
            roles.tx3
        );
        assert!(
            find(&expired, "Updated 3m ago", summary).rect.top()
                < find(&expired, "Reset, not read since", summary).rect.top()
        );
        crate::usage::close_summary(&mut window.usage);
        open_allowances(&mut window, &ctx);
        let modal = settled(&mut window, &ctx);
        assert_eq!(
            find(&modal, "Reset, not read since", below_bar).color,
            Color32::from_rgb(0x9a, 0xa3, 0xab)
        );
        no_text(&modal, "42%");
        no_text(&modal, "0% used");
        find(&modal, "Updated 3m ago", below_bar);
        window.usage.close(&ctx);
        settled(&mut window, &ctx);
        open_summary(&mut window, &ctx);
    }
}

#[test]
fn full_modal_selects_oauth_figures_instead_of_an_inactive_native_or_platform_message() {
    let (mut window, ctx, now) = fixture();
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    window.usage.allowances.weekly_for_test(99.0);
    open_allowances(&mut window, &ctx);
    let fallback = settled(&mut window, &ctx);
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    assert!(
        fallback.iter().any(|text| text.value.contains("99% used")),
        "positive control: {fallback:?}"
    );
    #[cfg(not(all(target_os = "linux", target_arch = "x86_64")))]
    find(
        &fallback,
        "Allowances are not available on this platform.",
        area(),
    );
    for agent in [Agent::Codex, Agent::Claude] {
        let feed = match agent {
            Agent::Codex => &mut window.usage.oauth.codex,
            Agent::Claude => &mut window.usage.oauth.claude,
        };
        let mut selected = reading(now, if agent == Agent::Codex { 42.0 } else { 38.0 });
        if agent == Agent::Claude {
            let window = selected.windows[0].clone();
            for i in 0..7 {
                let mut next = window.clone();
                next.name = format!("Extra window {i}");
                selected.windows.push(next);
            }
        }
        feed.fixture_reading(selected);
    }
    let modal = settled(&mut window, &ctx);
    let strip = crate::chrome::strip(&window, area());
    let chip = strip.chip.unwrap();
    let body = Rect::from_min_max(egui::pos2(0.0, strip.row.bottom()), area().max);
    let claude_chip = find(&modal, "38%", chip);
    let claude_full = find(&modal, "62% left · 38% used", body);
    assert_eq!(claude_chip.color, roles_for_chip(&ctx, &window));
    assert_eq!(claude_full.color, Color32::from_rgb(0x4a, 0xc2, 0x6b));
    assert!(claude_full.rect.top() > chip.bottom());
    let viewport = claude_full.clip;
    assert!(viewport.contains_rect(claude_full.rect));
    let scroll_at = claude_full.rect.center();
    let codex_heading = find(&modal, "Codex · Subscription allowances", viewport).rect;
    find(&modal, "Plan: Fixture selected account", viewport);
    for fragment in [
        "99% used",
        "unavailable on this platform",
        "unsupported on this platform",
        "This platform has not been verified",
    ] {
        no_text(&modal, fragment);
    }

    // The existing modal scrolls; a figure below its viewport must be reached by its real wheel
    // path, rather than by making the test window taller than the person's window.
    let mut scrolled = modal;
    for _ in 0..6 {
        scrolled = paint(
            &mut window,
            &ctx,
            vec![
                egui::Event::PointerMoved(scroll_at),
                egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: egui::vec2(0.0, -80.0),
                    modifiers: egui::Modifiers::NONE,
                    phase: egui::TouchPhase::Move,
                },
            ],
        );
        if scrolled
            .iter()
            .any(|text| text.value == "58% left · 42% used" && viewport.contains_rect(text.rect))
            && scrolled.iter().any(|text| {
                text.value == "Codex · Subscription allowances"
                    && text.rect.top() < codex_heading.top()
            })
        {
            break;
        }
    }
    let codex_chip = find(&scrolled, "42%", chip);
    let codex_full = find(&scrolled, "58% left · 42% used", viewport);
    assert_eq!(codex_chip.color, roles_for_chip(&ctx, &window));
    assert_eq!(codex_full.color, Color32::from_rgb(0x4a, 0xc2, 0x6b));
    assert!(codex_full.clip.contains_rect(codex_full.rect));
    assert!(codex_full.rect.top() > chip.bottom());
    assert!(
        find(&scrolled, "Codex · Subscription allowances", viewport)
            .rect
            .top()
            < codex_heading.top(),
        "wheel input did not move the actual modal content"
    );
    for fragment in [
        "99% used",
        "unavailable on this platform",
        "unsupported on this platform",
        "This platform has not been verified",
    ] {
        no_text(&scrolled, fragment);
    }
}

#[test]
fn selected_oauth_failure_and_retained_stale_reading_are_painted_in_both_surfaces() {
    let (mut window, ctx, now) = fixture();
    window
        .usage
        .oauth
        .codex
        .fixture_problem(Problem::Unreachable);
    open_allowances(&mut window, &ctx);
    let failed = settled(&mut window, &ctx);
    let strip = crate::chrome::strip(&window, area());
    let roles = crate::ui::style::roles(&ctx, &window.theme);
    assert_eq!(find(&failed, "!", strip.chip.unwrap()).color, roles.block);
    find(&failed, "Could not read Codex allowances.", area());
    no_text(&failed, "Official allowance reads are unsupported");

    window.usage.oauth.codex.fixture_reading(reading(now, 42.0));
    window.usage.oauth.codex.fixture_problem(Problem::SignIn);
    let stale = settled(&mut window, &ctx);
    assert_eq!(find(&stale, "—", strip.chip.unwrap()).color, roles.tx3);
    assert_eq!(
        find(&stale, "42% used", area()).color,
        Color32::from_rgb(0x9a, 0xa3, 0xab)
    );
    find(&stale, "Sign in again by using Codex.", area());
    find(&stale, "Updated 2m ago", area());
}
