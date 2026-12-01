#![cfg(test)]

use super::tests::{fixture, totals};
use super::*;
use crate::usage::chip::{Allowance, FIVE_HOURS, Named, Reading};
use usage_core::{Bucket, Day, DayModel, GroupKind, Model};

pub(super) fn populated(page: Page) -> View {
    let mut view = fixture();
    let now = chrono::Utc::now().timestamp();
    view.epoch_override = Some(now);
    for (feed, used) in [
        (&mut view.oauth.claude, 38.0),
        (&mut view.oauth.codex, 72.0),
    ] {
        feed.fixture_reading(Reading {
            observed_at: now - 120,
            windows: vec![
                Named {
                    name: "5-hour session".into(),
                    length: FIVE_HOURS,
                    extra: false,
                    window: Allowance {
                        used: Some(used),
                        resets_at: Some(now + 3600),
                        expired: false,
                    },
                },
                Named {
                    name: "Weekly".into(),
                    length: 604800,
                    extra: false,
                    window: Allowance {
                        used: Some(used / 2.0),
                        resets_at: Some(now + 86400),
                        expired: false,
                    },
                },
            ],
            plan: Some("Synthetic account".into()),
            ..Reading::default()
        });
    }
    let day = Local::now().date_naive();
    let s = view.snapshot.as_mut().unwrap();
    s.models = [Provider::Claude, Provider::Claude, Provider::Codex]
        .into_iter()
        .enumerate()
        .map(|(i, provider)| Model {
            provider,
            label: ["Claude Sonnet 4.6", "Claude Haiku 4.5", "GPT-5.3 Codex"][i].into(),
            group: GroupKind::Named,
            totals: totals((i as u128 + 1) * 465 * 123_456, (i as f64 + 1.0) * 46.5),
        })
        .collect();
    s.daily = (0..30)
        .rev()
        .map(|i| Day {
            date: day - chrono::Duration::days(i),
            totals: totals((i as u128 + 1) * 6 * 123_456, (i as f64 + 1.0) * 0.6),
        })
        .collect();
    s.day_models = s
        .daily
        .iter()
        .flat_map(|d| {
            (0..3).map(move |i| DayModel {
                date: d.date,
                group_index: i,
                totals: totals(
                    d.totals.tokens * (i as u128 + 1) / 6,
                    d.totals.estimate.as_ref().unwrap().usd * (i as f64 + 1.0) / 6.0,
                ),
            })
        })
        .collect();
    s.totals = totals(6 * 465 * 123_456, 279.0);
    s.buckets = (0..12)
        .map(|i| Bucket {
            label: format!("2026-11-30 {i:02}:00 +01:00"),
            totals: totals((i as u128 + 1) * 12_345, 1.0),
        })
        .collect();
    if page == Page::Hourly {
        view.granularity = Granularity::Hour;
        let range = view.effective_period().range().unwrap();
        view.requested_range = Some(range);
        let s = view.snapshot.as_mut().unwrap();
        s.granularity = Granularity::Hour;
        s.range = Some(range);
    }
    view.dashboard.page = page;
    prepare(&mut view);
    view
}

#[test]
fn capture_usage_reference_when_requested() {
    let Ok(directory) = std::env::var("IVY_USAGE_CAPTURE") else {
        return;
    };
    let directory = std::path::PathBuf::from(directory);
    std::fs::create_dir_all(&directory).unwrap();
    for (page, name) in [
        (Page::Overview, "overview"),
        (Page::Models, "models"),
        (Page::Daily, "daily"),
        (Page::Hourly, "hourly"),
        (Page::Allowances, "allowances"),
        (Page::Sources, "sources"),
    ] {
        for (width, height) in [(1160, 900), (1100, 740), (800, 480)] {
            let ctx = egui::Context::default();
            ctx.all_styles_mut(|s| s.animation_time = 0.0);
            crate::fonts::install_bundled(&ctx);
            let mut view = populated(page);
            let mut textures = std::collections::HashMap::new();
            let mut meshes = Vec::new();
            for _ in 0..4 {
                #[cfg(target_os = "linux")]
                let mut launch = None;
                let mut output = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(width as f32, height as f32),
                        )),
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
                for (id, deltas) in &output.textures_delta.set {
                    for delta in deltas {
                        let egui::ImageData::Color(image) = &delta.image;
                        let buffer = textures.entry(format!("{id:?}")).or_insert_with(|| {
                            image::RgbaImage::new(image.width() as u32, image.height() as u32)
                        });
                        let [x, y] = delta.pos.unwrap_or([0, 0]);
                        for iy in 0..image.height() {
                            for ix in 0..image.width() {
                                buffer.put_pixel(
                                    (x + ix) as u32,
                                    (y + iy) as u32,
                                    image::Rgba(image.pixels[iy * image.width() + ix].to_array()),
                                );
                            }
                        }
                    }
                }
                meshes = ctx.tessellate(std::mem::take(&mut output.shapes),1.0).into_iter().filter_map(|p| {
                    let egui::epaint::Primitive::Mesh(mesh) = p.primitive else { return None };
                    Some(serde_json::json!({"clip":[p.clip_rect.min.x,p.clip_rect.min.y,p.clip_rect.max.x,p.clip_rect.max.y],"texture":format!("{:?}",mesh.texture_id),"indices":mesh.indices,"vertices":mesh.vertices.iter().map(|v|[v.pos.x,v.pos.y,v.uv.x,v.uv.y,v.color.r() as f32,v.color.g() as f32,v.color.b() as f32,v.color.a() as f32]).collect::<Vec<_>>()}))
                }).collect();
                output.drop_without_applying_deltas();
            }
            assert!(!meshes.is_empty(), "{name} must paint");
            let name = format!("{name}-{width}x{height}");
            for (id, image) in textures {
                image
                    .save(directory.join(format!("{name}-{id}.png")))
                    .unwrap();
            }
            std::fs::write(
                directory.join(format!("{name}.json")),
                serde_json::to_vec(&meshes).unwrap(),
            )
            .unwrap();
        }
    }
}

#[test]
fn populated_pages_keep_navigation_and_modal_inside_real_viewports() {
    for (width, height) in [(1160.0, 900.0), (1100.0, 740.0), (800.0, 480.0)] {
        for page in [
            Page::Overview,
            Page::Models,
            Page::Daily,
            Page::Hourly,
            Page::Allowances,
            Page::Sources,
        ] {
            let ctx = egui::Context::default();
            ctx.all_styles_mut(|s| s.animation_time = 0.0);
            let mut view = populated(page);
            let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, height));
            for pass in 0..4 {
                #[cfg(target_os = "linux")]
                let mut launch = None;
                let mut out = ctx.run_ui(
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
                if pass >= 2 {
                    fn inspect(
                        shape: &egui::Shape,
                        clip: egui::Rect,
                        screen: egui::Rect,
                        labels: &mut Vec<(String, egui::Rect, egui::Rect)>,
                    ) {
                        match shape {
                            egui::Shape::Vec(shapes) => {
                                for shape in shapes {
                                    inspect(shape, clip, screen, labels);
                                }
                            }
                            egui::Shape::Text(text) => {
                                let rect = egui::Rect::from_min_size(text.pos, text.galley.size());
                                if clip.intersects(rect) {
                                    labels.push((text.galley.text().into(), rect, clip));
                                }
                            }
                            egui::Shape::Rect(rect)
                                if rect.corner_radius.nw == 10
                                    && rect.stroke.color == style::rgb(0x2a2f34)
                                    && rect.rect.width() > screen.width() * 0.8
                                    && rect.rect.height() > screen.height() * 0.8
                                    && rect.rect.height() <= screen.height() + 1.0 =>
                            {
                                assert!(
                                    rect.rect.left() >= -0.5
                                        && rect.rect.right() <= screen.right() + 0.5,
                                    "modal escaped viewport: {:?}",
                                    rect.rect
                                );
                            }
                            _ => {}
                        }
                    }
                    let mut labels = Vec::new();
                    for shape in &out.shapes {
                        inspect(&shape.shape, shape.clip_rect, screen, &mut labels);
                    }
                    for wanted in [
                        "AI usage",
                        "Overview",
                        "Models",
                        "Daily",
                        "Hourly",
                        "Allowances",
                        "Sources",
                    ] {
                        assert!(
                            labels.iter().any(|(s, r, clip)| s == wanted
                                && screen.contains_rect(*r)
                                && clip.contains_rect(*r)),
                            "missing {wanted} at {width}x{height}: {labels:?}"
                        );
                    }
                    let header: Vec<_> = labels
                        .iter()
                        .filter(|(s, _, _)| {
                            s.starts_with("Claude Code collected:")
                                || s.starts_with("Codex collected:")
                                || s.starts_with("Last ")
                        })
                        .map(|(_, r, _)| *r)
                        .collect();
                    for (i, a) in header.iter().enumerate() {
                        for b in &header[i + 1..] {
                            assert!(!a.intersects(*b), "overlapping header {a:?} {b:?}");
                        }
                    }
                }
                out.textures_delta.clear();
            }
        }
    }
}

#[test]
fn actual_allowance_paint_uses_theme_roles_and_six_point_tracks() {
    for theme in [
        Theme::default(),
        crate::theme::NamedTheme::IvyDay.theme(),
        crate::theme::NamedTheme::Nord.theme(),
    ] {
        let ctx = egui::Context::default();
        ctx.all_styles_mut(|s| s.animation_time = 0.0);
        let expected = style::Palette::of(&ctx, &theme);
        let mut view = populated(Page::Allowances);
        for pass in 0..4 {
            #[cfg(target_os = "linux")]
            let mut launch = None;
            let mut out = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1160.0, 900.0),
                    )),
                    ..Default::default()
                },
                |ui| {
                    super::super::show(
                        &mut view,
                        ui.ctx(),
                        &theme,
                        #[cfg(target_os = "linux")]
                        &mut launch,
                    );
                },
            );
            if pass >= 2 {
                let mut fills = Vec::new();
                let mut title = None;
                fn collect(
                    shape: &egui::Shape,
                    fills: &mut Vec<(egui::Color32, egui::Rect)>,
                    title: &mut Option<f32>,
                ) {
                    match shape {
                        egui::Shape::Vec(shapes) => {
                            for shape in shapes {
                                collect(shape, fills, title);
                            }
                        }
                        egui::Shape::Rect(rect) => fills.push((rect.fill, rect.rect)),
                        egui::Shape::Text(text) if text.galley.text() == "AI usage" => {
                            *title = Some(text.galley.job.sections[0].format.font_id.size)
                        }
                        _ => {}
                    }
                }
                for shape in &out.shapes {
                    collect(&shape.shape, &mut fills, &mut title);
                }
                assert_eq!(title, Some(18.0));
                assert!(
                    fills
                        .iter()
                        .any(|(c, r)| *c == expected.base && r.width() > 900.0)
                );
                assert!(
                    fills
                        .iter()
                        .any(|(c, r)| *c == expected.card && r.width() > 200.0)
                );
                assert!(
                    fills.iter().any(|(c, r)| *c == expected.green
                        && (r.height() - 6.0).abs() < 0.1
                        && r.width() > 20.0),
                    "missing selected allowance track"
                );
                if theme == Theme::default() {
                    assert_eq!(expected.base, style::rgb(0x0d1013));
                    assert_eq!(expected.card, style::rgb(0x16191c));
                    assert_eq!(expected.line, style::rgb(0x2a2f34));
                    assert_eq!(expected.ink, style::rgb(0xe6e8ea));
                    assert_eq!(expected.muted, style::rgb(0x9aa3ab));
                } else {
                    let roles = crate::ui::style::roles(&ctx, &theme);
                    assert_eq!(expected.base, roles.base);
                    assert_eq!(expected.card, roles.raised);
                    assert_eq!(expected.ink, roles.tx);
                }
            }
            out.textures_delta.clear();
        }
    }
}

#[test]
fn overview_compact_allowances_and_model_prices_remain_separate() {
    let ctx = egui::Context::default();
    ctx.all_styles_mut(|s| s.animation_time = 0.0);
    let mut view = populated(Page::Overview);
    for pass in 0..4 {
        #[cfg(target_os = "linux")]
        let mut launch = None;
        let mut out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1160.0, 900.0),
                )),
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
        if pass >= 2 {
            let mut labels = Vec::new();
            fn collect(
                shape: &egui::Shape,
                clip: egui::Rect,
                labels: &mut Vec<(String, egui::Rect)>,
            ) {
                match shape {
                    egui::Shape::Vec(shapes) => {
                        for shape in shapes {
                            collect(shape, clip, labels);
                        }
                    }
                    egui::Shape::Text(text) => {
                        let rect = egui::Rect::from_min_size(text.pos, text.galley.size());
                        if clip.contains_rect(rect) {
                            labels.push((text.galley.text().into(), rect));
                        }
                    }
                    _ => {}
                }
            }
            for shape in &out.shapes {
                collect(&shape.shape, shape.clip_rect, &mut labels);
            }
            let allowance = labels
                .iter()
                .find(|(t, r)| t == "Allowances" && r.left() > 700.0)
                .expect("sidebar allowance heading")
                .1;
            let top = labels
                .iter()
                .find(|(t, _)| t == "Top models")
                .expect("sidebar model heading")
                .1;
            assert!(
                top.top() - allowance.top() <= 400.0,
                "quota card exceeds 400 points: {allowance:?} {top:?}"
            );
            for name in ["Claude Sonnet 4.6", "Claude Haiku 4.5", "GPT-5.3 Codex"] {
                let model = labels
                    .iter()
                    .find(|(t, r)| t == name && r.top() > top.bottom())
                    .unwrap_or_else(|| panic!("missing sidebar model {name}: {labels:?}"))
                    .1;
                let prices: Vec<_> = labels
                    .iter()
                    .filter(|(t, r)| {
                        t.starts_with('$')
                            && (r.center().y - model.center().y).abs() < 3.0
                            && r.left() > 700.0
                    })
                    .collect();
                assert_eq!(
                    prices.len(),
                    1,
                    "model needs one price: {model:?} {prices:?}"
                );
                assert!(
                    !model.intersects(prices[0].1),
                    "model and price overlap: {model:?} {:?}",
                    prices[0].1
                );
            }
        }
        out.textures_delta.clear();
    }
}

#[test]
fn large_model_table_cells_align_without_overlap_and_daily_leader_is_visible() {
    fn texts(shapes: &[egui::epaint::ClippedShape]) -> Vec<(String, egui::Rect, egui::Rect)> {
        fn add(
            shape: &egui::Shape,
            clip: egui::Rect,
            out: &mut Vec<(String, egui::Rect, egui::Rect)>,
        ) {
            match shape {
                egui::Shape::Vec(shapes) => {
                    for shape in shapes {
                        add(shape, clip, out);
                    }
                }
                egui::Shape::Text(text) => {
                    let rect = egui::Rect::from_min_size(text.pos, text.galley.size());
                    if clip.intersects(rect) {
                        out.push((text.galley.text().into(), rect, clip));
                    }
                }
                _ => {}
            }
        }
        let mut out = Vec::new();
        for shape in shapes {
            add(&shape.shape, shape.clip_rect, &mut out);
        }
        out
    }
    let size = egui::vec2(1100.0, 740.0);
    for page in [Page::Models, Page::Daily] {
        let ctx = egui::Context::default();
        ctx.all_styles_mut(|s| s.animation_time = 0.0);
        crate::fonts::install_bundled(&ctx);
        let mut view = populated(page);
        if page == Page::Models {
            let t = &mut view.snapshot.as_mut().unwrap().models[2].totals;
            t.uncached_input = 11_111_111;
            t.output = 22_222_222;
            t.cache_read = 33_333_333;
            t.cache_write = 44_444_444;
            t.tokens = 177_777_777;
            t.estimate.as_mut().unwrap().usd = 139.5;
            prepare(&mut view);
        }
        for pass in 0..4 {
            #[cfg(target_os = "linux")]
            let mut launch = None;
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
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
            if pass >= 2 {
                let painted = texts(&output.shapes);
                let find = |wanted: &str| {
                    painted
                        .iter()
                        .find(|(t, r, c)| t == wanted && c.contains_rect(*r))
                        .unwrap_or_else(|| panic!("missing or clipped {wanted}: {painted:?}"))
                };
                if page == Page::Models {
                    let model = find("GPT-5.3 Codex · Codex").1;
                    let mut previous = model;
                    for (header, value) in [
                        ("Input", "11111111"),
                        ("Output", "22222222"),
                        ("Cache read", "33333333"),
                        ("Cache write", "44444444"),
                        ("Total", "177777777"),
                        ("Est. cost", "USD 139.500000"),
                    ] {
                        let heading = find(header).1;
                        let cell = find(value).1;
                        assert!(
                            (heading.right() - cell.right()).abs() < 1.0,
                            "{header}: {heading:?} {cell:?}"
                        );
                        assert!(cell.top() > heading.bottom());
                        assert!(
                            previous.right() <= cell.left(),
                            "overlapping table cells: {previous:?} {cell:?}"
                        );
                        assert!(
                            (previous.center().y - cell.center().y).abs() < 15.0,
                            "different rows: {previous:?} {cell:?}"
                        );
                        previous = cell;
                    }
                } else {
                    let heading = find("Top model · tokens").1;
                    let leader = find("GPT-5.3 Codex").1;
                    assert!(leader.top() > heading.bottom());
                    assert!(leader.left() >= heading.left() - 160.0);
                }
            }
            output.textures_delta.clear();
        }
    }
}
