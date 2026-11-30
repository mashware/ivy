//! Draft-only controls; preview values are examples, never provider observations.
use super::Editor;
use crate::settings::{BarItem, BarItems, PercentMode, Usage};
use eframe::egui;

fn value(editor: &Editor, key: &str) -> String {
    editor
        .draft
        .as_ref()
        .unwrap()
        .fields
        .iter()
        .find(|f| f.key == key)
        .expect("usage setting exists")
        .value
        .clone()
}
fn set(editor: &mut Editor, key: &str, value: String) {
    editor
        .draft
        .as_mut()
        .unwrap()
        .fields
        .iter_mut()
        .find(|f| f.key == key)
        .expect("usage setting exists")
        .value = value;
}
fn draft(editor: &Editor) -> Usage {
    Usage {
        bar_items: BarItems::parse(&value(editor, "usage.bar.items")).unwrap_or_default(),
        percent: if value(editor, "usage.bar.percent") == "left" {
            PercentMode::Left
        } else {
            PercentMode::Used
        },
        codex_sign_in: value(editor, "usage.codex.sign_in") == "on",
        codex_client: value(editor, "usage.codex.client") == "on",
    }
}
pub(super) fn show(editor: &mut Editor, ui: &mut egui::Ui) {
    if ui.available_width() >= 590.0 {
        ui.columns(2, |columns| {
            choices(editor, &mut columns[0]);
            preview(&mut columns[1], draft(editor));
        });
    } else {
        choices(editor, ui);
        ui.add_space(16.0);
        preview(ui, draft(editor));
    }
    ui.add_space(16.0);
    grants(editor, ui);
}
fn choices(editor: &mut Editor, ui: &mut egui::Ui) {
    ui.strong("Show in the bar");
    let mut items = draft(editor).bar_items;
    for (item, label) in BarItem::ALL.into_iter().zip([
        "Agent colour dot",
        "Claude 5-hour window",
        "When it resets",
        "Claude weekly window",
        "Codex 5-hour window",
        "Estimated cost today",
    ]) {
        let mut checked = items.contains(item);
        if ui.checkbox(&mut checked, label).changed() {
            items.set(item, checked);
            set(editor, "usage.bar.items", items.written());
        }
    }
    ui.add_space(12.0);
    ui.strong("Percentages show");
    let mut mode = draft(editor).percent;
    for (choice, label) in [
        (PercentMode::Used, "How much is used"),
        (PercentMode::Left, "How much is left"),
    ] {
        if ui.radio_value(&mut mode, choice, label).changed() {
            set(
                editor,
                "usage.bar.percent",
                if mode == PercentMode::Left {
                    "left"
                } else {
                    "used"
                }
                .into(),
            );
        }
    }
}
fn preview(ui: &mut egui::Ui, usage: Usage) {
    ui.strong("Preview - example values");
    ui.weak("Ivy title bar; no account is read.");
    let text = preview_text(usage);
    egui::Frame::group(ui.style()).show(ui, |ui| {
        ui.set_min_width((ui.available_width() - 8.0).max(0.0));
        ui.label(egui::RichText::new(text).monospace());
    });
    ui.add_space(12.0);
    ui.weak("Only enabled sources appear in the real bar. The dot decorates percentage items. Reset can appear on its own.");
    ui.weak("A click opens the summary; Open AI usage opens the full view. No reading stays unknown, never 0%.");
}
fn preview_text(usage: Usage) -> String {
    let mut pieces = Vec::new();
    let dot = usage.bar_items.contains(BarItem::AgentDot);
    for (item, used, label) in [
        (BarItem::Claude5h, 38, "5h"),
        (BarItem::Reset, 0, "18:26"),
        (BarItem::ClaudeWeekly, 6, "W"),
        (BarItem::Codex5h, 82, "5h"),
        (BarItem::CostToday, 0, "$0.04"),
    ] {
        if !usage.bar_items.contains(item) {
            continue;
        }
        if matches!(item, BarItem::Reset | BarItem::CostToday) {
            pieces.push(label.into());
            continue;
        }
        let percent = if usage.percent == PercentMode::Left {
            format!("{}% left", 100 - used)
        } else {
            format!("{used}%")
        };
        pieces.push(format!("{}{label} {percent}", if dot { "* " } else { "" }));
    }
    if pieces.is_empty() {
        "Bar hidden".into()
    } else {
        pieces.join("  ")
    }
}
fn grants(editor: &mut Editor, ui: &mut egui::Ui) {
    ui.separator();
    ui.strong("Codex allowance sources");
    ui.weak("These independent permissions persist after restart. Save applies them; Cancel discards changes. Selecting bar items or collecting local history grants neither permission.");
    for (key, label, disclosure, sign_in) in [
        (
            "usage.codex.sign_in",
            "Enable Codex sign-in allowance",
            "Reads the existing Codex sign-in credential to request your allowance from OpenAI. Does not sign you in or change credentials.",
            true,
        ),
        (
            "usage.codex.client",
            "Enable Codex official-client allowance",
            "Runs the installed official Codex client to read its allowance. This permission does not authorize reading the sign-in credential directly.",
            false,
        ),
    ] {
        let mut enabled = value(editor, key) == "on";
        if ui.checkbox(&mut enabled, label).changed() {
            set(editor, key, if enabled { "on" } else { "off" }.into());
            if sign_in {
                editor.usage_enable_intent.sign_in = enabled;
            } else {
                editor.usage_enable_intent.client = enabled;
            }
        }
        ui.weak(disclosure);
    }
}

#[cfg(test)]
mod tests;
