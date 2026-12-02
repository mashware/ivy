//! Consecutive native movement handoffs (D66).
use super::super::*;

fn area() -> Rect {
    Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1400.0, 800.0))
}

fn button(at: egui::Pos2, pressed: bool) -> egui::Event {
    egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    }
}

fn pass(
    window: &mut Window,
    ctx: &egui::Context,
    time: f64,
    events: Vec<egui::Event>,
) -> Vec<ViewportCommand> {
    let mut output = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(area()),
            time: Some(time),
            events,
            ..Default::default()
        },
        |ui| {
            let metrics = CellMetrics::measure(ui.ctx(), egui::FontId::monospace(window.font_size));
            let owned = before_keys(window, ui, &metrics);
            let tabs = strip(window, ui.max_rect()).tabs;
            crate::tab_bar::handle_clicks(window, ui, tabs, &metrics, owned);
        },
    );
    output.textures_delta.clear();
    output
        .viewport_output
        .remove(&egui::ViewportId::ROOT)
        .unwrap()
        .commands
}

fn ready() -> (Window, egui::Context) {
    let mut window = crate::tests::window_of_tabs([["sleep 30", "sleep 30"]; 2]);
    window.chrome.enable();
    let ctx = egui::Context::default();
    prepare(&ctx);
    for time in [0.0, 0.1] {
        pass(&mut window, &ctx, time, vec![]);
    }
    (window, ctx)
}

fn drag_points(window: &Window) -> [egui::Pos2; 2] {
    let geometry = strip(window, area());
    let tabs = crate::tab_bar::occupied(geometry.tabs, window.tabs.len()).unwrap();
    let middle = egui::pos2(
        (tabs.right() + geometry.right_start) / 2.0,
        geometry.row.center().y,
    );
    let above = egui::pos2(tabs.center().x, 5.5);
    assert!(above.y < tabs.top(), "the second target is above the tabs");
    assert!(resize_direction(area(), middle).is_none());
    assert!(resize_direction(area(), above).is_none());
    [middle, above]
}

fn starts(commands: &[ViewportCommand]) -> usize {
    commands
        .iter()
        .filter(|cmd| matches!(cmd, ViewportCommand::StartDrag))
        .count()
}

#[test]
fn repeated_native_drags_start_without_any_returned_releases() {
    for target in 0..2 {
        let (mut window, ctx) = ready();
        let at = drag_points(&window)[target];
        for attempt in 0..3 {
            let time = 1.0 + f64::from(attempt);
            let pressed = pass(
                &mut window,
                &ctx,
                time,
                vec![egui::Event::PointerMoved(at), button(at, true)],
            );
            let moved = pass(
                &mut window,
                &ctx,
                time + 0.1,
                vec![egui::Event::PointerMoved(at + egui::vec2(12.0, 0.0))],
            );
            assert_eq!(starts(&pressed), 0, "target {target}, attempt {attempt}");
            assert_eq!(
                starts(&moved),
                1,
                "target {target}, attempt {attempt}: {moved:?}"
            );
            assert!(
                !moved
                    .iter()
                    .any(|cmd| matches!(cmd, ViewportCommand::Maximized(_)))
            );
            // Deliberately omit the release, as during the operating system's move loop.
        }
    }
}

#[test]
fn a_tab_click_after_native_movement_needs_no_missing_release_to_recover() {
    let (mut window, ctx) = ready();
    let at = drag_points(&window)[0];
    pass(
        &mut window,
        &ctx,
        1.0,
        vec![egui::Event::PointerMoved(at), button(at, true)],
    );
    let moved = pass(
        &mut window,
        &ctx,
        1.1,
        vec![egui::Event::PointerMoved(at + egui::vec2(12.0, 0.0))],
    );
    assert_eq!(starts(&moved), 1);
    let tabs = strip(&window, area()).tabs;
    let second = crate::tab_bar::title_card(tabs, 1, window.tabs.len()).center();
    assert_eq!(window.active, 0);
    pass(
        &mut window,
        &ctx,
        2.0,
        vec![egui::Event::PointerMoved(second), button(second, true)],
    );
    pass(&mut window, &ctx, 2.1, vec![button(second, false)]);
    assert_eq!(
        window.active, 1,
        "the next tab click must reach the tab strip"
    );
}

#[test]
fn ordinary_double_click_still_maximizes_without_starting_native_movement() {
    let (mut window, ctx) = ready();
    let at = drag_points(&window)[0];
    let mut commands = Vec::new();
    for (time, pressed) in [(1.0, true), (1.05, false), (1.15, true), (1.20, false)] {
        commands.extend(pass(
            &mut window,
            &ctx,
            time,
            vec![egui::Event::PointerMoved(at), button(at, pressed)],
        ));
    }
    assert_eq!(starts(&commands), 0, "{commands:?}");
    assert_eq!(
        commands
            .iter()
            .filter(|cmd| matches!(cmd, ViewportCommand::Maximized(true)))
            .count(),
        1,
        "{commands:?}",
    );
}
