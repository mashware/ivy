#![cfg(test)]

//! A glance at allowances must leave console keyboard and mouse input alone; only the summary's
//! own rectangle may claim a gesture (D134).

use super::Source;
use super::bar_tests::{area, codex, integrated, painted};
use crate::{Window, painter::CellMetrics};
use eframe::egui;

fn press(at: egui::Pos2) -> Vec<egui::Event> {
    vec![
        egui::Event::PointerMoved(at),
        egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        },
    ]
}

fn release(at: egui::Pos2) -> Vec<egui::Event> {
    vec![egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: egui::Modifiers::NONE,
    }]
}

fn click(window: &mut Window, ctx: &egui::Context, area: egui::Rect, at: egui::Pos2) {
    painted(window, ctx, area, press(at));
    painted(window, ctx, area, release(at));
    painted(window, ctx, area, vec![]);
}

/// The consoles' fills and text, each at the opacity it was painted with — what a dimmed pass
/// changes; a text colour alone does not, because dimming lowers the opacity, not the colour. What
/// falls under the summary is left out: it is the summary's own paint, not the consoles'.
fn inks(
    shapes: &[egui::epaint::ClippedShape],
    consoles: egui::Rect,
    summary: egui::Rect,
) -> Vec<egui::Color32> {
    let mut inks: Vec<_> = shapes
        .iter()
        .filter_map(|s| match &s.shape {
            egui::Shape::Text(text)
                if consoles.contains(text.pos) && !summary.expand(2.0).contains(text.pos) =>
            {
                Some(
                    text.override_text_color
                        .unwrap_or(text.galley.job.sections[0].format.color)
                        .gamma_multiply(text.opacity_factor),
                )
            }
            egui::Shape::Rect(rect)
                if consoles.contains_rect(rect.rect) && !summary.intersects(rect.rect) =>
            {
                Some(rect.fill)
            }
            _ => None,
        })
        .collect();
    inks.sort_by_key(|c| c.to_array());
    inks.dedup();
    inks
}

fn open_summary(window: &mut Window, ctx: &egui::Context, area: egui::Rect) -> egui::Rect {
    let chip = crate::chrome::strip(window, area)
        .chip
        .expect("the chip is shown");
    click(window, ctx, area, window.usage.chip.hugged(chip).center());
    crate::usage::chip_summary(&window.usage).expect("a click on the chip opens the summary")
}

#[test]
fn the_summary_neither_dims_nor_takes_the_consoles_input_and_escape_is_not_its_key() {
    let (mut window, ctx) = integrated();
    let area = area(1400.0);
    window.usage.chip.forced = Some(codex());
    for _ in 0..2 {
        painted(&mut window, &ctx, area, vec![]);
    }
    let metrics = CellMetrics::measure(&ctx, egui::FontId::monospace(window.font_size));
    let consoles = crate::tab_bar::geometry(&window, area, &metrics).consoles;
    let plain = painted(&mut window, &ctx, area, vec![]);
    let summary = open_summary(&mut window, &ctx, area);
    assert!(
        consoles.intersects(summary),
        "the summary floats over a console"
    );
    assert!(!crate::chrome::is_modal(&window, &ctx));
    assert!(!window.usage.blocks(&ctx));
    let open = painted(&mut window, &ctx, area, vec![]);
    let plain = inks(&plain, consoles, summary);
    assert!(!plain.is_empty(), "no console paint was found");
    assert_eq!(inks(&open, consoles, summary), plain, "the summary dimmed");

    // Escape belongs to the console: the summary does not close on it.
    let escape = egui::Event::Key {
        key: egui::Key::Escape,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    };
    painted(&mut window, &ctx, area, vec![escape]);
    assert!(crate::usage::chip_summary(&window.usage).is_some());

    // A press on the summary stays there; the same press with it closed reaches the console.
    let left = egui::pos2(consoles.left() + 20.0, consoles.center().y);
    let inside = summary.center();
    click(&mut window, &ctx, area, left);
    let focused = window.active().focus;
    let summary = open_summary(&mut window, &ctx, area);
    assert!(summary.contains(inside));
    click(&mut window, &ctx, area, inside);
    assert!(crate::usage::chip_summary(&window.usage).is_some());
    assert_eq!(window.active().focus, focused, "the press went through");
    let chip = crate::chrome::strip(&window, area).chip.unwrap();
    let chip = window.usage.chip.hugged(chip).center();
    click(&mut window, &ctx, area, chip);
    assert!(
        crate::usage::chip_summary(&window.usage).is_none(),
        "a second click closes it"
    );
    click(&mut window, &ctx, area, inside);
    assert_ne!(
        window.active().focus,
        focused,
        "control: with the summary closed the same press reaches the console"
    );
}

/// A press outside closes the summary and still reaches what it landed on; «Open AI usage» opens
/// the modal view.
#[test]
fn a_press_outside_closes_the_summary_and_open_ai_usage_opens_the_view() {
    let (mut window, ctx) = integrated();
    let area = area(1400.0);
    window.usage.chip.forced = Some(codex());
    for _ in 0..2 {
        painted(&mut window, &ctx, area, vec![]);
    }
    let metrics = CellMetrics::measure(&ctx, egui::FontId::monospace(window.font_size));
    let consoles = crate::tab_bar::geometry(&window, area, &metrics).consoles;
    let left = egui::pos2(consoles.left() + 20.0, consoles.bottom() - 20.0);
    let right = egui::pos2(consoles.right() - 20.0, consoles.bottom() - 20.0);
    click(&mut window, &ctx, area, left);
    let focused = window.active().focus;
    open_summary(&mut window, &ctx, area);
    click(&mut window, &ctx, area, right);
    assert!(crate::usage::chip_summary(&window.usage).is_none());
    assert_ne!(
        window.active().focus,
        focused,
        "the press that closed the summary did not reach the console"
    );

    let summary = open_summary(&mut window, &ctx, area);
    assert!(!window.usage.blocks(&ctx));
    // «Open AI usage» is the summary's bottom-left button.
    let button = egui::pos2(summary.left() + 40.0, summary.bottom() - 40.0);
    painted(&mut window, &ctx, area, press(button));
    painted(&mut window, &ctx, area, release(button));
    assert!(window.usage.blocks(&ctx), "the AI usage view did not open");
    assert!(crate::usage::chip_summary(&window.usage).is_none());
}

/// Both agents with readings: Claude 38 % of its five hours, Codex 85 % of a weekly-only plan.
fn both() -> (Source, Source) {
    use super::{Allowance, FIVE_HOURS, Named, Reading, WEEK};
    let now = chrono::Utc::now().timestamp();
    let named = |name: &str, length, used| Named {
        name: name.into(),
        length,
        extra: false,
        window: Allowance {
            used: Some(used),
            resets_at: Some(now + 3600),
            expired: false,
        },
    };
    let claude = Reading {
        observed_at: now,
        windows: vec![
            named("5-hour session", FIVE_HOURS, 38.0),
            named("Weekly", WEEK, 6.0),
        ],
        last_failure: None,
        ..Default::default()
    };
    let codex = Reading {
        observed_at: now,
        windows: vec![named("Weekly", WEEK, 85.0)],
        last_failure: None,
        ..Default::default()
    };
    (Source::Read(claude), Source::Read(codex))
}

/// The tab row's bottom, where the header starts when there are tabs.
fn below_tabs(summary: egui::Rect) -> f32 {
    summary.top() + 10.0 + 44.0
}

fn header(shapes: &[egui::epaint::ClippedShape], top: f32) -> Option<String> {
    shapes.iter().find_map(|shape| match &shape.shape {
        egui::Shape::Text(text)
            if text.pos.y > top && ["Claude Code", "Codex"].contains(&text.galley.text()) =>
        {
            Some(text.galley.text().to_owned())
        }
        _ => None,
    })
}

fn ready(window: &mut Window, ctx: &egui::Context, area: egui::Rect, sources: (Source, Source)) {
    window.usage.chip.forced = Some(sources);
    for _ in 0..2 {
        painted(window, ctx, area, vec![]);
    }
}

/// The summary as the design lays it out: both agents' tabs, a header with the agent and when it
/// was read, each window with its figure and reset, and «Open AI usage» as a menu row — painted,
/// in that order from the top.
#[test]
fn the_summary_paints_tabs_header_windows_and_footer_in_order() {
    let (mut window, ctx) = integrated();
    let area = area(1400.0);
    ready(&mut window, &ctx, area, both());
    let summary = open_summary(&mut window, &ctx, area);
    let shapes = painted(&mut window, &ctx, area, vec![]);
    let at = |wanted: &str| {
        shapes.iter().find_map(|shape| match &shape.shape {
            egui::Shape::Text(text) if text.galley.text() == wanted => Some(text.pos),
            _ => None,
        })
    };
    let order = [
        "Claude Code",
        "Updated just now",
        "5-hour session",
        "38% used",
        "Open AI usage",
    ];
    let positions: Vec<_> = order
        .iter()
        .map(|text| at(text).unwrap_or_else(|| panic!("{text} was not painted")))
        .collect();
    assert!(positions.iter().all(|pos| summary.contains(*pos)));
    assert!(
        positions.windows(2).all(|pair| pair[0].y <= pair[1].y),
        "{positions:?}"
    );
    assert!(at("Codex").is_some_and(|tab| (tab.y - positions[0].y).abs() < 1.0));
}

/// With both agents on the chip the summary opens on the first, Claude; a tab picked is kept
/// while it stays open and forgotten once it closes.
#[test]
fn with_both_agents_it_opens_on_claude_and_forgets_a_picked_tab_once_closed() {
    let (mut window, ctx) = integrated();
    let area = area(1400.0);
    ready(&mut window, &ctx, area, both());
    let summary = open_summary(&mut window, &ctx, area);
    let top = below_tabs(summary);
    let shown = |window: &mut Window| header(&painted(window, &ctx, area, vec![]), top);
    assert_eq!(shown(&mut window).as_deref(), Some("Claude Code"));
    let codex_tab = egui::pos2(summary.right() - 60.0, summary.top() + 30.0);
    click(&mut window, &ctx, area, codex_tab);
    assert_eq!(shown(&mut window).as_deref(), Some("Codex"));
    let chip = crate::chrome::strip(&window, area).chip.unwrap();
    let chip = window.usage.chip.hugged(chip).center();
    click(&mut window, &ctx, area, chip);
    assert!(crate::usage::chip_summary(&window.usage).is_none());
    open_summary(&mut window, &ctx, area);
    assert_eq!(shown(&mut window).as_deref(), Some("Claude Code"));
}

/// Each tab's thin bar is the share of the window the chip shows for that agent, in the chip's
/// tone: Claude's 5 hours at 38 % in its own colour, Codex's week at 85 % in amber.
#[test]
fn each_tabs_bar_is_the_chips_window_in_the_chips_tone() {
    let (mut window, ctx) = integrated();
    let area = area(1400.0);
    ready(&mut window, &ctx, area, both());
    let summary = open_summary(&mut window, &ctx, area);
    let shapes = painted(&mut window, &ctx, area, vec![]);
    let roles = crate::ui::style::roles(&ctx, &window.theme);
    let claude = super::surface::dot(super::Agent::Claude, &window.theme);
    let bars: Vec<_> = shapes
        .iter()
        .filter_map(|shape| match &shape.shape {
            egui::Shape::Rect(rect)
                if (rect.rect.height() - 3.0).abs() < 0.01
                    && rect.rect.top() < below_tabs(summary)
                    && summary.contains_rect(rect.rect) =>
            {
                Some((rect.rect, rect.fill))
            }
            _ => None,
        })
        .collect();
    let fill = |color: egui::Color32| {
        bars.iter()
            .find(|(_, fill)| *fill == color)
            .unwrap_or_else(|| panic!("no bar in {color:?}: {bars:?}"))
            .0
    };
    let track = |bar: egui::Rect| {
        bars.iter()
            .find(|(rect, fill)| *fill == roles.line && rect.left() == bar.left())
            .unwrap()
            .0
    };
    let (claude_bar, codex_bar) = (fill(claude), fill(roles.wait));
    assert!(claude_bar.center().x < codex_bar.center().x);
    let share = |bar: egui::Rect| bar.width() / track(bar).width();
    assert!(
        (share(claude_bar) - 0.38).abs() < 0.01,
        "{}",
        share(claude_bar)
    );
    assert!(
        (share(codex_bar) - 0.85).abs() < 0.01,
        "{}",
        share(codex_bar)
    );
}

/// Without a reporting launch Claude is not on the chip, so it gets no tab: the summary is
/// Codex's alone, and a discreet line says where Claude's figures come from.
#[test]
fn without_a_reporting_launch_there_is_no_claude_tab() {
    let (mut window, ctx) = integrated();
    let area = area(1400.0);
    ready(&mut window, &ctx, area, codex());
    let summary = open_summary(&mut window, &ctx, area);
    let shapes = painted(&mut window, &ctx, area, vec![]);
    let texts = super::bar_tests::texts(&shapes);
    assert!(!texts.iter().any(|text| text == "Claude Code"), "{texts:?}");
    assert_eq!(header(&shapes, summary.top()).as_deref(), Some("Codex"));
    assert!(
        texts
            .iter()
            .any(|text| text == "Claude: start it with reporting from AI usage"),
        "{texts:?}"
    );

    // No reading yet: the header stays and the windows section says why.
    let waiting = Source::Waiting("Codex reads on · reading now…".into());
    window.usage.chip.forced = Some((Source::Off, waiting));
    painted(&mut window, &ctx, area, vec![]);
    let texts = super::bar_tests::texts(&painted(&mut window, &ctx, area, vec![]));
    for wanted in [
        "Codex",
        "Waiting for the first reading.",
        "Codex reads on · reading now…",
        "Open AI usage",
    ] {
        assert!(
            texts.iter().any(|text| text == wanted),
            "{wanted}: {texts:?}"
        );
    }
}

/// The owner's window through its own sources rather than forced readings: a weekly-only Codex
/// plan, a failed read, no Claude reporting. The summary shows Codex alone every time it opens,
/// whichever way it was closed. Linux x86_64 only: elsewhere Codex reads are unsupported and
/// there is no chip to click.
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
#[test]
fn the_owners_window_shows_codex_alone_on_every_open() {
    for failed in [false, true] {
        for way in ["chip", "console", "board", "open AI usage"] {
            let (mut window, ctx) = integrated();
            let area = area(1400.0);
            if failed {
                window.usage.allowances.fail_for_test();
            } else {
                window.usage.allowances.weekly_for_test(85.0);
            }
            for _ in 0..2 {
                painted(&mut window, &ctx, area, vec![]);
            }
            for round in 0..2 {
                let summary = open_summary(&mut window, &ctx, area);
                let shapes = painted(&mut window, &ctx, area, vec![]);
                let texts = super::bar_tests::texts(&shapes);
                assert_eq!(
                    header(&shapes, summary.top()).as_deref(),
                    Some("Codex"),
                    "{way} {round}"
                );
                assert!(!texts.iter().any(|text| text == "Claude Code"), "{texts:?}");
                let wanted = if failed {
                    "Could not read Codex allowances."
                } else {
                    "85% used"
                };
                assert!(texts.iter().any(|text| text == wanted), "{texts:?}");
                match way {
                    "chip" => {
                        let chip = crate::chrome::strip(&window, area).chip.unwrap();
                        let chip = window.usage.chip.hugged(chip).center();
                        click(&mut window, &ctx, area, chip);
                    }
                    "console" => click(&mut window, &ctx, area, egui::pos2(100.0, 500.0)),
                    "board" => {
                        let row = crate::chrome::strip(&window, area).row;
                        let board = crate::chrome::strip::slots(row).board.center();
                        click(&mut window, &ctx, area, board);
                        click(&mut window, &ctx, area, board);
                    }
                    _ => {
                        let open = egui::pos2(summary.left() + 40.0, summary.bottom() - 40.0);
                        click(&mut window, &ctx, area, open);
                        let escape = egui::Event::Key {
                            key: egui::Key::Escape,
                            physical_key: None,
                            pressed: true,
                            repeat: false,
                            modifiers: egui::Modifiers::NONE,
                        };
                        painted(&mut window, &ctx, area, vec![escape]);
                        painted(&mut window, &ctx, area, vec![]);
                    }
                }
                assert!(crate::usage::chip_summary(&window.usage).is_none(), "{way}");
                assert!(!window.usage.blocks(&ctx), "{way}");
            }
        }
    }
}

#[test]
fn disabling_every_source_closes_the_summary_and_forgets_its_tab() {
    let (mut window, ctx) = integrated();
    let area = area(1600.0);
    ready(&mut window, &ctx, area, both());
    open_summary(&mut window, &ctx, area);
    window.usage.chip.tab = Some(super::Agent::Codex);
    window.usage.chip.forced = Some((Source::Off, Source::Off));
    let shapes = painted(&mut window, &ctx, area, vec![]);
    assert!(crate::usage::chip_summary(&window.usage).is_none());
    assert!(
        !super::bar_tests::texts(&shapes)
            .iter()
            .any(|text| text == "Open AI usage")
    );
    window.usage.chip.forced = Some(both());
    let shapes = painted(&mut window, &ctx, area, vec![]);
    assert!(crate::usage::chip_summary(&window.usage).is_none());
    assert!(
        !super::bar_tests::texts(&shapes)
            .iter()
            .any(|text| text == "Open AI usage")
    );
    let summary = open_summary(&mut window, &ctx, area);
    let shapes = painted(&mut window, &ctx, area, vec![]);
    assert_eq!(
        header(&shapes, below_tabs(summary)).as_deref(),
        Some("Claude Code")
    );
}

crate::windows_unix_omission!(
    the_summary_blocks_buttons_and_keeps_keyboard_input_during_motion,
    "unix-only: uses stty raw mode and cat to witness the console program's input"
);

crate::windows_unix_omission!(
    gentle_composer_takes_over_an_open_summary_without_leaking_its_draft,
    "unix-only: uses stty raw mode and cat to witness independent console input"
);

#[cfg(unix)]
#[test]
fn gentle_composer_takes_over_an_open_summary_without_leaking_its_draft() {
    use std::time::Duration;
    use term_core::received::Received;

    let received = [
        Received::new("chip-gentle-first"),
        Received::new("chip-gentle-second"),
    ];
    let scripts = received
        .each_ref()
        .map(|input| input.script("stty raw -echo"));
    let mut window = crate::tests::window_of_tabs([[scripts[0].as_str(), scripts[1].as_str()]]);
    for input in &received {
        input.wait_until_ready(Duration::from_secs(5));
    }
    window.chrome.enable();
    window.headers = window.headers.integrated(true);
    window.gentle_enabled = true;
    let ctx = egui::Context::default();
    let area = area(1600.0);
    ready(&mut window, &ctx, area, codex());
    let console = window.active().panes()[1]
        .painted_console
        .as_ref()
        .unwrap()
        .area;
    click(&mut window, &ctx, area, console.center());
    let focused = window.active().focus;
    assert_eq!(focused, window.active().panes()[1].name);
    let summary = open_summary(&mut window, &ctx, area);
    painted(
        &mut window,
        &ctx,
        area,
        vec![egui::Event::Text("BEFORE".into())],
    );
    assert_eq!(received[1].wait_for(6, Duration::from_secs(5)), b"BEFORE");

    crate::chrome::gentle_task::start(&mut window, &ctx);
    for _ in 0..2 {
        painted(&mut window, &ctx, area, vec![]);
    }
    let shapes = painted(&mut window, &ctx, area, vec![]);
    let labels = super::bar_tests::texts(&shapes);
    assert!(labels.iter().any(|text| text == "Start task"), "{labels:?}");
    assert!(
        !labels.iter().any(|text| text == "Open AI usage"),
        "the summary remained painted over the Gentle composer: {labels:?}"
    );
    assert!(crate::usage::chip_summary(&window.usage).is_none());
    assert_eq!(window.active().focus, focused);

    let at = summary.center();
    painted(
        &mut window,
        &ctx,
        area,
        vec![
            egui::Event::PointerMoved(at),
            egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Secondary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
            egui::Event::Text("PRIVATE".into()),
        ],
    );
    painted(
        &mut window,
        &ctx,
        area,
        vec![
            egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Line,
                delta: egui::vec2(0.0, 1.0),
                modifiers: egui::Modifiers::NONE,
                phase: egui::TouchPhase::Move,
            },
            egui::Event::Paste(" PASTED".into()),
        ],
    );
    painted(
        &mut window,
        &ctx,
        area,
        vec![
            egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Secondary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            },
            egui::Event::Text(" RELEASE".into()),
        ],
    );
    let draft = super::bar_tests::texts(&painted(&mut window, &ctx, area, vec![]));
    assert!(
        draft.iter().any(|text| text == "PRIVATE PASTED RELEASE"),
        "the Gentle draft did not retain combined pointer/keyboard input: {draft:?}"
    );
    painted(
        &mut window,
        &ctx,
        area,
        vec![
            egui::Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            },
            egui::Event::Text("DISMISS".into()),
        ],
    );
    let resumed = painted(
        &mut window,
        &ctx,
        area,
        vec![egui::Event::Text("AFTER".into())],
    );
    assert!(
        !super::bar_tests::texts(&resumed)
            .iter()
            .any(|text| text == "Start task")
    );
    assert_eq!(window.active().focus, focused);
    for pane in window.active_mut().panes_mut() {
        pane.pty.write(b"END").unwrap();
    }
    for (input, expected) in received.iter().zip([b"END".as_slice(), b"BEFOREAFTEREND"]) {
        assert_eq!(
            input.wait_for(expected.len(), Duration::from_secs(5)),
            expected,
            "composer input reached a console or changed the return target"
        );
    }
}

#[cfg(unix)]
#[test]
fn the_summary_blocks_buttons_and_keeps_keyboard_input_during_motion() {
    use std::time::Duration;
    use term_core::received::Received;
    let received = [
        Received::new("chip-mouse-first"),
        Received::new("chip-mouse-second"),
    ];
    let scripts = received
        .each_ref()
        .map(|input| input.script("stty raw -echo"));
    let mut window = crate::tests::window_of_tabs([[scripts[0].as_str(), scripts[1].as_str()]]);
    for input in &received {
        input.wait_until_ready(Duration::from_secs(5));
    }
    window.chrome.enable();
    window.headers = window.headers.integrated(true);
    let ctx = egui::Context::default();
    let area = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1600.0, 480.0));
    let now = chrono::Utc::now().timestamp_millis();
    let range = usage_core::DateRange {
        start_ms: now - 1000,
        end_ms: now + 86_400_000,
    };
    crate::usage::cost::fixture(
        &mut window.usage,
        usage_core::UsageSummary {
            range: usage_core::SummaryRange {
                today: range,
                last_30_days: range,
            },
            today: usage_core::Totals::default(),
            last_30_days: usage_core::Totals::default(),
            status: usage_core::Status::Ready,
        },
    );
    ready(&mut window, &ctx, area, both());
    let focus = window.active().focus;
    let chip = crate::chrome::strip(&window, area).chip.unwrap();
    let chip = window.usage.chip.hugged(chip).center();
    for opens in [true, false, true] {
        let mut down = press(chip);
        down.push(egui::Event::Text("chip-down".into()));
        painted(&mut window, &ctx, area, down);
        painted(
            &mut window,
            &ctx,
            area,
            vec![egui::Event::Text("chip-held".into())],
        );
        let mut up = release(chip);
        up.push(egui::Event::Text("chip-up".into()));
        painted(&mut window, &ctx, area, up);
        painted(&mut window, &ctx, area, vec![]);
        assert_eq!(crate::usage::chip_summary(&window.usage).is_some(), opens);
        assert_eq!(window.active().focus, focus);
    }
    let summary = crate::usage::chip_summary(&window.usage).unwrap();
    let inside = window
        .active()
        .panes()
        .iter()
        .find_map(|pane| {
            let console = pane.painted_console.as_ref()?.area;
            let covered = console.intersect(summary.shrink(10.0));
            covered.is_positive().then_some(covered.center())
        })
        .expect("the summary covers a console's actual text area");
    for pane in window.active_mut().panes_mut() {
        pane.screen.advance(b"\x1b[?1003h\x1b[?1006h");
        assert!(pane.screen.mouse_reporting().motion);
    }
    painted(
        &mut window,
        &ctx,
        area,
        vec![
            egui::Event::PointerMoved(inside),
            egui::Event::Text("typed".into()),
        ],
    );
    let released = egui::pos2(
        area.left() + 10.0,
        crate::chrome::strip(&window, area).row.center().y,
    );
    for button in [
        egui::PointerButton::Primary,
        egui::PointerButton::Secondary,
        egui::PointerButton::Middle,
    ] {
        for pressed in [true, false] {
            painted(
                &mut window,
                &ctx,
                area,
                vec![
                    egui::Event::PointerButton {
                        pos: if pressed { inside } else { released },
                        button,
                        pressed,
                        modifiers: egui::Modifiers::NONE,
                    },
                    egui::Event::Text(if pressed { "press" } else { "release" }.into()),
                ],
            );
            if pressed {
                painted(
                    &mut window,
                    &ctx,
                    area,
                    vec![
                        egui::Event::PointerMoved(egui::pos2(
                            area.left() + 30.0,
                            area.bottom() - 30.0,
                        )),
                        egui::Event::Text("held".into()),
                        egui::Event::ModifiersChanged(egui::Modifiers {
                            ctrl: true,
                            shift: true,
                            ..egui::Modifiers::NONE
                        }),
                        egui::Event::Paste("paste".into()),
                        egui::Event::ModifiersChanged(egui::Modifiers::NONE),
                        egui::Event::Key {
                            key: egui::Key::ArrowLeft,
                            physical_key: None,
                            pressed: true,
                            repeat: false,
                            modifiers: egui::Modifiers::NONE,
                        },
                    ],
                );
            }
        }
    }
    painted(
        &mut window,
        &ctx,
        area,
        vec![
            egui::Event::PointerMoved(inside),
            egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Line,
                delta: egui::vec2(0.0, 1.0),
                modifiers: egui::Modifiers::NONE,
                phase: egui::TouchPhase::Move,
            },
            egui::Event::Text("wheel".into()),
        ],
    );
    for pane in window.active_mut().panes_mut() {
        pane.pty.write(b"blocked").unwrap();
    }
    let expected: Vec<_> = window
        .active()
        .panes()
        .iter()
        .map(|pane| {
            if pane.name == focus {
                [
                    b"chip-downchip-heldchip-up".repeat(3).as_slice(),
                    b"typedpressheldpaste\x1b[Dreleasepressheldpaste\x1b[Dreleasepressheldpaste\x1b[Dreleasewheelblocked",
                ].concat()
            } else {
                b"blocked".to_vec()
            }
        })
        .collect();
    for (input, expected) in received.iter().zip(&expected) {
        assert_eq!(
            input.wait_for(expected.len(), Duration::from_secs(5)),
            expected.as_slice()
        );
    }
    window.usage.chip.close_summary();
    painted(&mut window, &ctx, area, vec![]);
    let metrics = CellMetrics::measure(&ctx, egui::FontId::monospace(window.font_size));
    let controls: Vec<_> = window
        .active()
        .panes()
        .iter()
        .zip(&expected)
        .map(|(pane, previous)| {
            let mut bytes = previous.to_vec();
            if let Some(cell) = pane
                .painted_console
                .as_ref()
                .and_then(|painted| pane.cell_under(painted.area, inside, &metrics))
            {
                for report in [
                    crate::mouse::MouseReport::Press(egui::PointerButton::Primary),
                    crate::mouse::MouseReport::Release(egui::PointerButton::Primary),
                ] {
                    bytes.extend(
                        crate::mouse::encode(
                            report,
                            crate::mouse::CellPos::from_zero(cell.row, cell.col),
                            pane.screen.mouse_reporting(),
                            egui::Modifiers::NONE,
                        )
                        .unwrap(),
                    );
                }
            }
            bytes.extend(b"control");
            bytes
        })
        .collect();
    painted(&mut window, &ctx, area, press(inside));
    painted(&mut window, &ctx, area, release(inside));
    for pane in window.active_mut().panes_mut() {
        pane.pty.write(b"control").unwrap();
    }
    let got: Vec<_> = received
        .iter()
        .zip(&controls)
        .map(|(input, expected)| input.wait_for(expected.len(), Duration::from_secs(5)))
        .collect();
    assert!(
        got.iter()
            .any(|bytes| bytes.windows(4).any(|part| part == b"\x1b[<0")),
        "{got:?}"
    );
    assert!(
        got.iter().all(|bytes| bytes.ends_with(b"control")),
        "{got:?}"
    );
    assert_eq!(got, controls);
}
