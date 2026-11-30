use super::super::{View, chip};
use crate::theme::Theme;
use eframe::egui;

pub(super) fn paint(view: &View, ui: &mut egui::Ui, theme: &Theme) {
    let now = view.epoch();
    let (claude, codex) = chip::selected_sources(view, now);
    if let Some(next) = chip::next_change(&[&claude, &codex], now) {
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_secs((next - now) as u64));
    }
    let sources = [
        (
            chip::Agent::Claude,
            &claude,
            view.oauth.claude.source(now).is_some(),
        ),
        (
            chip::Agent::Codex,
            &codex,
            view.oauth.codex.source(now).is_some(),
        ),
    ];
    let columns = if ui.available_width() >= 800.0 { 2 } else { 1 };
    let width = (ui.available_width() - 30.0) / columns as f32;
    egui::Grid::new("dashboard-allowance-cards")
        .num_columns(columns)
        .spacing([12.0, 12.0])
        .show(ui, |ui| {
            for (index, (agent, source, sign_in)) in sources.iter().enumerate() {
                egui::Frame::group(ui.style()).show(ui, |ui| {
                    ui.set_width(width);
                    ui.vertical(|ui| card(ui, *agent, source, *sign_in, now, theme));
                });
                if (index + 1) % columns == 0 {
                    ui.end_row();
                }
            }
        });
}

fn card(
    ui: &mut egui::Ui,
    agent: chip::Agent,
    source: &chip::Source,
    sign_in: bool,
    now: i64,
    theme: &Theme,
) {
    let roles = crate::ui::style::roles(ui.ctx(), theme);
    ui.strong(format!("{} · Subscription allowances", agent.name()));
    if let Some(plan) = source.reading().and_then(|r| r.plan.as_deref()) {
        ui.small(format!("Plan: {plan}"));
    }
    ui.small(if sign_in {
        "Selected source: client sign-in"
    } else if agent == chip::Agent::Claude {
        "Selected source: Claude reporting launch"
    } else {
        "Selected source: installed Codex client"
    });
    let panel = chip::summary::describe(agent, source, now, &chrono::Local);
    if let Some(updated) = panel.updated {
        ui.small(updated);
    }
    if let Some(stale) = panel.stale {
        ui.small(stale);
    }
    if let Some(failure) = panel.failure {
        ui.colored_label(roles.block, failure);
    }
    match panel.body {
        chip::summary::Body::Message { text, hint, tone } => {
            ui.colored_label(
                if tone == chip::Tone::Failed {
                    roles.block
                } else {
                    roles.tx3
                },
                text,
            );
            if let Some(hint) = hint {
                ui.small(hint);
            }
        }
        chip::summary::Body::Windows(rows) => {
            for row in rows {
                ui.label(row.name);
                let color = match row.tone {
                    chip::Tone::Red => roles.block,
                    chip::Tone::Amber => roles.wait,
                    chip::Tone::Stale | chip::Tone::Unavailable => roles.tx3,
                    _ => roles.tx,
                };
                ui.colored_label(color, &row.used_text);
                if let Some(used) = row.used {
                    let fill = if row.tone == chip::Tone::Normal {
                        roles.done
                    } else {
                        color
                    };
                    ui.add(
                        egui::ProgressBar::new(((100.0 - used) / 100.0) as f32)
                            .fill(fill)
                            .text(format!("{} left", chip::percent(100.0 - used))),
                    );
                }
                ui.small(row.reset.as_deref().unwrap_or("Reset unavailable"));
                ui.small(row.pace.as_deref().unwrap_or("Pace unavailable"));
            }
        }
    }
    ui.small("Account not verified · subscription windows are not token or dollar balances.");
}
