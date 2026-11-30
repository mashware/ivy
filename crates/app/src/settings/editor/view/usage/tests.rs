use super::*;
use crate::settings::{document::Document, editor::UsageEnableIntent};
fn texts(shape: &egui::epaint::Shape, out: &mut Vec<(String, egui::Rect)>) {
    match shape {
        egui::epaint::Shape::Text(t) => out.push((
            t.galley.text().into(),
            t.galley.rect.translate(t.pos.to_vec2()),
        )),
        egui::epaint::Shape::Vec(v) => {
            for s in v {
                texts(s, out);
            }
        }
        _ => {}
    }
}
fn frame(
    editor: &mut Editor,
    ctx: &egui::Context,
    width: f32,
    events: Vec<egui::Event>,
) -> Vec<(String, egui::Rect)> {
    let out = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(width, 1000.0),
            )),
            events,
            ..Default::default()
        },
        |ui| super::super::show(editor, ui.ctx(), &mut Default::default()),
    );
    let mut result = vec![];
    for s in &out.shapes {
        texts(&s.shape, &mut result);
    }
    out.drop_without_applying_deltas();
    result
}
fn click(editor: &mut Editor, ctx: &egui::Context, width: f32, label: &str) {
    frame(editor, ctx, width, vec![]);
    let text = frame(editor, ctx, width, vec![]);
    let at = text
        .iter()
        .find(|(s, _)| s == label)
        .unwrap_or_else(|| panic!("missing {label}: {text:?}"))
        .1
        .center();
    frame(
        editor,
        ctx,
        width,
        vec![
            egui::Event::PointerMoved(at),
            egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: Default::default(),
            },
            egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: Default::default(),
            },
        ],
    );
}
#[test]
fn usage_controls_change_example_and_cancel_leaves_disk_unchanged() {
    for width in [1100.0, 520.0] {
        let path =
            std::env::temp_dir().join(format!("usage-settings-ui-{}-{width}", std::process::id()));
        let original = "# keep\nusage.codex.client=on\n";
        std::fs::write(&path, original).unwrap();
        let mut editor = Editor::resolved(crate::settings::Entry::Normal, None);
        editor.open(Some(path.clone()));
        editor.section = 5;
        let ctx = egui::Context::default();
        click(&mut editor, &ctx, width, "Claude 5-hour window");
        assert!(!draft(&editor).bar_items.contains(BarItem::Claude5h));
        click(&mut editor, &ctx, width, "How much is left");
        if width < 600.0 {
            frame(
                &mut editor,
                &ctx,
                width,
                vec![
                    egui::Event::PointerMoved(egui::pos2(300.0, 600.0)),
                    egui::Event::MouseWheel {
                        phase: egui::TouchPhase::Move,
                        unit: egui::MouseWheelUnit::Point,
                        delta: egui::vec2(0.0, -360.0),
                        modifiers: Default::default(),
                    },
                ],
            );
            for _ in 0..12 {
                frame(&mut editor, &ctx, width, vec![]);
            }
        }
        let text = frame(&mut editor, &ctx, width, vec![]);
        assert!(
            text.iter()
                .any(|(s, _)| s.contains("18% left") && !s.contains("62% left")),
            "{text:?}"
        );
        assert_eq!(editor.usage_enable_intent, UsageEnableIntent::default());
        assert!(editor.fonts.is_none());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), original);
        click(&mut editor, &ctx, width, "Cancel");
        assert!(!editor.is_open());
        assert_eq!(editor.usage_enable_intent, UsageEnableIntent::default());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), original);
        std::fs::remove_file(path).unwrap();
    }
}
#[test]
fn usage_grant_clicks_are_independent_and_save_round_trips_choices() {
    let path = std::env::temp_dir().join(format!("usage-settings-grant-{}", std::process::id()));
    std::fs::write(&path, "# keep\n").unwrap();
    let mut editor = Editor::resolved(crate::settings::Entry::Normal, None);
    editor.open(Some(path.clone()));
    editor.section = 5;
    let ctx = egui::Context::default();
    click(&mut editor, &ctx, 1100.0, "Enable Codex sign-in allowance");
    assert_eq!(
        editor.usage_enable_intent,
        UsageEnableIntent {
            sign_in: true,
            client: false
        }
    );
    assert!(draft(&editor).codex_sign_in);
    assert!(!draft(&editor).codex_client);
    click(&mut editor, &ctx, 1100.0, "Codex 5-hour window");
    click(&mut editor, &ctx, 1100.0, "How much is left");
    click(&mut editor, &ctx, 1100.0, "Save changes");
    let text = std::fs::read_to_string(&path).unwrap();
    let usage = crate::settings::interpret(&text).unwrap().0.usage;
    assert!(!usage.bar_items.contains(BarItem::Codex5h));
    assert!(usage.codex_sign_in);
    assert!(!usage.codex_client);
    assert_eq!(usage.percent, PercentMode::Left);
    assert!(text.starts_with("# keep\n"));
    editor.open(Some(path.clone()));
    assert_eq!(editor.usage_enable_intent, UsageEnableIntent::default());
    std::fs::remove_file(path).unwrap();
}
#[test]
fn usage_preview_keeps_dot_decorative_and_reset_independent() {
    let mut editor = Editor {
        draft: Some(Document::new("usage.bar.items=agent_dot\n".into())),
        ..Default::default()
    };
    assert_eq!(preview_text(draft(&editor)), "Bar hidden");
    set(&mut editor, "usage.bar.items", "reset".into());
    assert_eq!(preview_text(draft(&editor)), "18:26");
}
