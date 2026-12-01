#![cfg(test)]

use super::visual_tests::populated;
use super::*;

#[derive(Clone, Debug)]
struct Text {
    value: String,
    rect: egui::Rect,
    color: egui::Color32,
    glyph_bounds: egui::Rect,
}

fn collect(
    shape: &egui::Shape,
    clip: egui::Rect,
    texts: &mut Vec<Text>,
    rects: &mut Vec<(egui::Rect, egui::Color32)>,
) {
    match shape {
        egui::Shape::Vec(shapes) => {
            for shape in shapes {
                collect(shape, clip, texts, rects);
            }
        }
        egui::Shape::Text(t) => {
            let rect = egui::Rect::from_min_size(t.pos, t.galley.size());
            if clip.contains_rect(rect) {
                let color = t
                    .override_text_color
                    .unwrap_or_else(|| t.galley.job.sections[0].format.color);
                texts.push(Text {
                    value: t.galley.text().into(),
                    rect,
                    color,
                    glyph_bounds: t.galley.mesh_bounds.translate(t.pos.to_vec2()),
                });
            }
        }
        egui::Shape::Rect(r) => rects.push((r.rect, r.fill)),
        _ => {}
    }
}

fn paint(
    view: &mut View,
    theme: &Theme,
    size: egui::Vec2,
) -> (Vec<Text>, Vec<(egui::Rect, egui::Color32)>) {
    let ctx = egui::Context::default();
    ctx.all_styles_mut(|s| s.animation_time = 0.0);
    crate::fonts::install_bundled(&ctx);
    let mut result = (Vec::new(), Vec::new());
    for _ in 0..4 {
        #[cfg(target_os = "linux")]
        let mut launch = None;
        let mut out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                ..Default::default()
            },
            |ui| {
                super::super::show(
                    view,
                    ui.ctx(),
                    theme,
                    #[cfg(target_os = "linux")]
                    &mut launch,
                )
            },
        );
        result = (Vec::new(), Vec::new());
        for shape in &out.shapes {
            collect(&shape.shape, shape.clip_rect, &mut result.0, &mut result.1);
        }
        out.textures_delta.clear();
    }
    result
}

#[test]
fn partial_compact_tokens_never_round_above_known_amount() {
    for (amount, expected) in [
        (1999, "≥1.99K"),
        (999_999, "≥999K"),
        (1_999_999, "≥1.99M"),
        (1_999_999_999, "≥1.99B"),
    ] {
        let mut view = populated(Page::Overview);
        let totals = &mut view.snapshot.as_mut().unwrap().totals;
        totals.tokens = amount;
        totals.tokens_known = true;
        totals.partial = true;
        let (texts, _) = paint(&mut view, &Theme::default(), egui::vec2(1160.0, 900.0));
        assert!(
            texts.iter().any(|t| t.value == expected),
            "{amount}: {texts:?}"
        );
    }
}

fn luminance(color: egui::Color32) -> f64 {
    let channel = |v: u8| {
        let v = f64::from(v) / 255.0;
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * channel(color.r()) + 0.7152 * channel(color.g()) + 0.0722 * channel(color.b())
}
fn contrast(a: egui::Color32, b: egui::Color32) -> f64 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

#[test]
fn model_numeric_cells_are_readable_on_the_painted_card() {
    for theme in [
        crate::theme::NamedTheme::IvyDay.theme(),
        crate::theme::NamedTheme::IvyDay
            .theme()
            .with_colors(&crate::settings::Colors {
                background: Some(egui::Color32::from_rgb(240, 235, 220)),
                panel: Some(egui::Color32::from_rgb(250, 245, 230)),
                foreground: Some(egui::Color32::from_rgb(20, 20, 20)),
                focus: Some(egui::Color32::WHITE),
                ..Default::default()
            }),
    ] {
        let mut view = populated(Page::Models);
        let t = &mut view.snapshot.as_mut().unwrap().models[2].totals;
        t.uncached_input = 11_111_111;
        t.output = 22_222_222;
        t.cache_read = 33_333_333;
        t.cache_write = 44_444_444;
        t.tokens = 177_777_777;
        t.estimate.as_mut().unwrap().usd = 139.5;
        prepare(&mut view);
        let (texts, rects) = paint(&mut view, &theme, egui::vec2(1160.0, 900.0));
        for value in ["11.1M", "22.2M", "33.3M", "44.4M", "178M", "$139.50"] {
            let text = texts
                .iter()
                .find(|t| t.value == value)
                .unwrap_or_else(|| panic!("missing {value}: {texts:?}"));
            let background = rects
                .iter()
                .filter(|(r, c)| c.a() == 255 && r.contains_rect(text.rect) && r.width() > 200.0)
                .min_by(|a, b| a.0.area().total_cmp(&b.0.area()))
                .expect("numeric cell backing")
                .1;
            assert!(
                contrast(text.color, background) >= 4.5,
                "{value}: {:?} on {:?}, ratio {}",
                text.color,
                background,
                contrast(text.color, background)
            );
        }
    }
}

#[test]
fn short_history_cards_and_their_footers_reach_the_viewport_bottom() {
    for size in [egui::vec2(1100.0, 740.0), egui::vec2(800.0, 480.0)] {
        for (page, heading, caveat) in [
            (
                Page::Models,
                "Models by estimated cost",
                "Estimated at API list rates",
            ),
            (Page::Daily, "Daily usage", "A day marked partial"),
            (Page::Hourly, "Hourly usage", "An hour marked partial"),
        ] {
            let mut view = populated(page);
            let snapshot = view.snapshot.as_mut().unwrap();
            snapshot.models.truncate(1);
            snapshot.daily.truncate(1);
            snapshot.buckets.truncate(1);
            snapshot.day_models.retain(|d| d.group_index == 0);
            prepare(&mut view);
            let (texts, rects) = paint(&mut view, &Theme::default(), size);
            let title = texts
                .iter()
                .find(|t| t.value == heading)
                .unwrap_or_else(|| panic!("missing {heading}: {texts:?}"));
            let card = rects
                .iter()
                .filter(|(r, c)| {
                    c.a() == 255
                        && r.contains_rect(title.rect)
                        && r.width() > 200.0
                        && r.height() > 100.0
                })
                .min_by(|a, b| a.0.area().total_cmp(&b.0.area()))
                .expect("history card")
                .0;
            let footer = texts
                .iter()
                .find(|t| t.value.starts_with(caveat))
                .unwrap_or_else(|| panic!("missing footer: {texts:?}"));
            assert!(
                card.bottom() > size.y - 100.0,
                "{heading} card too short at {size:?}: {card:?}"
            );
            assert!(
                card.bottom() - footer.rect.bottom() < 60.0,
                "{heading} footer far from card bottom: {card:?} {footer:?}"
            );
            for nav in ["AI usage", "Models", "Daily", "Hourly"] {
                assert!(
                    texts.iter().any(|t| t.value == nav),
                    "{nav} missing at {size:?}"
                );
            }
        }
    }
}

#[test]
fn chart_and_legend_paint_distinct_colors_for_each_same_provider_model() {
    use usage_core::{Day, DayModel, GroupKind, Model};
    let mut view = populated(Page::Overview);
    let s = view.snapshot.as_mut().unwrap();
    let day = Local::now().date_naive();
    s.models = [
        (Provider::Claude, "Claude Opus 4.7"),
        (Provider::Claude, "Claude Sonnet 4.5"),
        (Provider::Claude, "Claude Sonnet 4.6"),
        (Provider::Claude, "Claude Haiku 4.5"),
        (Provider::Codex, "GPT-5.3 Codex"),
        (Provider::Codex, "GPT-5.4 Codex"),
    ]
    .into_iter()
    .map(|(provider, label)| Model {
        provider,
        label: label.into(),
        group: GroupKind::Named,
        totals: super::tests::totals(100, 1.0),
    })
    .collect();
    s.daily = vec![Day {
        date: day,
        totals: super::tests::totals(600, 6.0),
    }];
    s.day_models = (0..6)
        .map(|group_index| DayModel {
            date: day,
            group_index,
            totals: super::tests::totals(100, 1.0),
        })
        .collect();
    let ctx = egui::Context::default();
    crate::fonts::install_bundled(&ctx);
    let mut metric = chart::Metric::Tokens;
    // Isolate six series identities from multiline galley bounds; viewport witnesses use the modal.
    for pass in 0..3 {
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1400.0, 900.0),
                )),
                ..Default::default()
            },
            |ui| {
                style::apply(ui, &Theme::default());
                chart::paint(ui, s, &mut metric);
            },
        );
        if pass == 2 {
            let mut labels = Vec::new();
            let mut rects = Vec::new();
            let mut dots = Vec::new();
            fn circles(shape: &egui::Shape, dots: &mut Vec<(egui::Pos2, egui::Color32)>) {
                match shape {
                    egui::Shape::Vec(shapes) => {
                        for shape in shapes {
                            circles(shape, dots);
                        }
                    }
                    egui::Shape::Circle(c) if c.radius == 4.0 => dots.push((c.center, c.fill)),
                    _ => {}
                }
            }
            for shape in &output.shapes {
                collect(&shape.shape, shape.clip_rect, &mut labels, &mut rects);
                circles(&shape.shape, &mut dots);
            }
            let colors: Vec<_> = (0..6).map(|i| chart::series_color(s, i)).collect();
            assert_eq!(colors[0], style::rgb(0xd97757));
            assert_eq!(colors[1], style::rgb(0xf0b99a));
            assert_eq!(colors[3], style::rgb(0xc9b8ae));
            assert_eq!(colors[4], style::rgb(0x4ea1ff));
            assert_ne!(colors[1], colors[2]);
            assert_ne!(colors[4], colors[5]);
            for (i, model) in s.models.iter().enumerate() {
                let label = labels
                    .iter()
                    .find(|t| t.value.starts_with(&model.label))
                    .unwrap();
                assert!(
                    dots.iter().any(|(pos, color)| *color == colors[i]
                        && pos.x < label.glyph_bounds.left()
                        && label.glyph_bounds.left() - pos.x < 30.0
                        && (pos.y - label.rect.center().y).abs() < 5.0),
                    "missing legend marker for {}: {dots:?} {label:?}",
                    model.label
                );
                assert!(
                    rects.iter().any(|(rect, color)| *color == colors[i]
                        && rect.width() < 40.0
                        && rect.height() > 10.0),
                    "missing stack for {}: {rects:?}",
                    model.label
                );
            }
        }
        output.textures_delta.clear();
    }
}

#[test]
fn overflowing_history_scrolls_while_navigation_and_close_stay_reachable() {
    fn frame(
        window: &mut crate::Window,
        ctx: &egui::Context,
        size: egui::Vec2,
        events: Vec<egui::Event>,
    ) -> Vec<Text> {
        let mut out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                events,
                ..Default::default()
            },
            |ui| crate::usage::begin_pass(window, ui),
        );
        let mut texts = Vec::new();
        let mut rects = Vec::new();
        for shape in &out.shapes {
            collect(&shape.shape, shape.clip_rect, &mut texts, &mut rects);
        }
        out.textures_delta.clear();
        texts
    }
    fn click(window: &mut crate::Window, ctx: &egui::Context, size: egui::Vec2, at: egui::Pos2) {
        for pressed in [true, false] {
            frame(
                window,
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
    for size in [egui::vec2(1100.0, 740.0), egui::vec2(800.0, 480.0)] {
        let mut window = crate::tests::window_of_tabs([["sleep 30", "sleep 30"]]);
        window.usage = populated(Page::Daily);
        window.usage.measuring = true;
        let ctx = egui::Context::default();
        ctx.all_styles_mut(|s| s.animation_time = 0.0);
        crate::fonts::install_bundled(&ctx);
        for _ in 0..3 {
            frame(&mut window, &ctx, size, vec![]);
        }
        let before = frame(&mut window, &ctx, size, vec![]);
        let title = before.iter().find(|t| t.value == "AI usage").unwrap().rect;
        let heading = before
            .iter()
            .find(|t| t.value == "Daily usage")
            .unwrap()
            .rect;
        let at = egui::pos2(
            heading.center().x,
            (heading.bottom() + 100.0).min(size.y - 40.0),
        );
        for _ in 0..20 {
            frame(
                &mut window,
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
        let after = frame(&mut window, &ctx, size, vec![]);
        assert_eq!(
            after
                .iter()
                .find(|t| t.value == "AI usage")
                .unwrap()
                .rect
                .top(),
            title.top()
        );
        assert!(
            after
                .iter()
                .any(|t| t.value.starts_with("A day marked partial")),
            "footer never reached by wheel: {after:?}"
        );
        let models = after
            .iter()
            .find(|t| t.value == "Models")
            .unwrap()
            .rect
            .center();
        click(&mut window, &ctx, size, models);
        let after = frame(&mut window, &ctx, size, vec![]);
        assert!(after.iter().any(|t| t.value == "Models by estimated cost"));
        let close = after
            .iter()
            .find(|t| t.value.is_empty() && t.rect.top() < title.bottom())
            .expect("close control")
            .rect
            .center();
        click(&mut window, &ctx, size, close);
        let closed = frame(&mut window, &ctx, size, vec![]);
        assert!(
            closed.iter().all(|t| t.value != "AI usage"),
            "dialog still painted after close"
        );
    }
}

fn families(view: &mut View, size: egui::Vec2) -> Vec<(String, egui::FontFamily)> {
    let ctx = egui::Context::default();
    ctx.all_styles_mut(|s| s.animation_time = 0.0);
    crate::fonts::install_bundled(&ctx);
    let mut found = Vec::new();
    for _ in 0..4 {
        #[cfg(target_os = "linux")]
        let mut launch = None;
        let mut out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                ..Default::default()
            },
            |ui| {
                super::super::show(
                    view,
                    ui.ctx(),
                    &Theme::default(),
                    #[cfg(target_os = "linux")]
                    &mut launch,
                )
            },
        );
        fn walk(shape: &egui::Shape, out: &mut Vec<(String, egui::FontFamily)>) {
            match shape {
                egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| walk(s, out)),
                egui::Shape::Text(t) => out.push((
                    t.galley.text().into(),
                    t.galley.job.sections[0].format.font_id.family.clone(),
                )),
                _ => {}
            }
        }
        found.clear();
        for shape in &out.shapes {
            walk(&shape.shape, &mut found);
        }
        out.textures_delta.clear();
    }
    found
}

#[test]
fn card_and_dialog_titles_use_the_semibold_face() {
    let ctx = egui::Context::default();
    crate::fonts::install_bundled(&ctx);
    // egui has no fonts to ask about until a pass has run.
    ctx.run_ui(egui::RawInput::default(), |_| {})
        .textures_delta
        .clear();
    let semibold = crate::fonts::ui_weight(&ctx, 600);
    assert_ne!(semibold, egui::FontFamily::Proportional);
    for (page, titles) in [
        (
            Page::Overview,
            &["AI usage", "Tokens per day", "Allowances", "Top models"][..],
        ),
        (Page::Models, &["Models by estimated cost"][..]),
        (Page::Daily, &["Daily usage"][..]),
        (Page::Hourly, &["Hourly usage"][..]),
    ] {
        let found = families(&mut populated(page), egui::vec2(1160.0, 900.0));
        for title in titles {
            let family = found
                .iter()
                .filter(|(text, _)| text == title)
                .map(|(_, family)| family)
                .next_back()
                .unwrap_or_else(|| panic!("missing {title}: {found:?}"));
            assert_eq!(*family, semibold, "{title}");
        }
    }
}

#[test]
fn a_long_model_name_is_cut_inside_its_column() {
    let mut view = populated(Page::Models);
    let label = "claude-a-very-long-model-name-for-a-narrow-column-v1";
    view.snapshot.as_mut().unwrap().models[0].label = label.into();
    prepare(&mut view);
    let (texts, _) = paint(&mut view, &Theme::default(), egui::vec2(800.0, 480.0));
    let input = texts
        .iter()
        .find(|t| t.value == "Input")
        .expect("Input header");
    // A truncated galley keeps its whole text; what it paints is what is cut.
    let name = texts
        .iter()
        .find(|t| t.value == label && t.rect.top() > input.rect.bottom())
        .unwrap_or_else(|| panic!("model row: {texts:?}"));
    assert!(
        name.glyph_bounds.right() < input.glyph_bounds.left() - 30.0,
        "{name:?} runs into {input:?}"
    );
}

#[test]
fn chart_names_its_first_middle_and_last_dates() {
    let mut view = populated(Page::Overview);
    let (texts, _) = paint(&mut view, &Theme::default(), egui::vec2(1160.0, 900.0));
    let today = Local::now().date_naive();
    let first = today - chrono::Duration::days(29);
    let dates: Vec<_> = [first, first + chrono::Duration::days(14), today]
        .into_iter()
        .map(|d| {
            let wanted = d.format("%b %-d").to_string();
            texts
                .iter()
                .filter(|t| t.value == wanted)
                .max_by(|a, b| a.rect.top().total_cmp(&b.rect.top()))
                .unwrap_or_else(|| panic!("missing {wanted}: {texts:?}"))
                .rect
        })
        .collect();
    assert!(dates[0].center().x < dates[1].center().x);
    assert!(dates[1].center().x < dates[2].center().x);
    assert!((dates[0].center().y - dates[2].center().y).abs() < 1.0);
}

#[test]
fn top_models_show_each_complete_share() {
    let mut view = populated(Page::Overview);
    let (texts, _) = paint(&mut view, &Theme::default(), egui::vec2(1160.0, 900.0));
    for (name, share) in [
        ("GPT-5.3 Codex", "50%"),
        ("Claude Haiku 4.5", "33%"),
        ("Claude Sonnet 4.6", "17%"),
    ] {
        let row = texts
            .iter()
            .find(|t| t.value == name && t.rect.left() > 700.0)
            .unwrap_or_else(|| panic!("missing {name}"));
        assert!(
            texts.iter().any(|t| t.value == share
                && t.rect.left() > row.rect.right()
                && (t.rect.center().y - row.rect.center().y).abs() < 2.0),
            "{name} lacks {share}: {texts:?}"
        );
    }
}
