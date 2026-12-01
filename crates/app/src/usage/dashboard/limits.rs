use super::{
    super::{View, chip},
    style,
};
use crate::theme::Theme;
use eframe::egui;

pub(super) fn paint(view: &View, ui: &mut egui::Ui, _theme: &Theme) {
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
    let columns = if ui.available_width() >= 700.0 { 2 } else { 1 };
    let frame = style::card(ui);
    let gap = 12.0;
    let width = ((ui.available_width() - gap * (columns - 1) as f32) / columns as f32
        - frame.total_margin().sum().x)
        .max(0.0);
    egui::Grid::new("dashboard-allowance-cards")
        .num_columns(columns)
        .spacing([gap, gap])
        .show(ui, |ui| {
            for (index, (agent, source, sign_in)) in sources.iter().enumerate() {
                frame.show(ui, |ui| {
                    ui.set_width(width);
                    ui.vertical(|ui| card(ui, *agent, source, *sign_in, now));
                });
                if (index + 1) % columns == 0 {
                    ui.end_row();
                }
            }
        });
}

/// Returns whether `Details` was clicked: there is no allowance history to link to (D138), so the
/// artboard's `History` link opens the Allowances view instead.
pub(super) fn paint_compact(view: &View, ui: &mut egui::Ui, _theme: &Theme) -> bool {
    let now = view.epoch();
    let (claude, codex) = chip::selected_sources(view, now);
    if let Some(next) = chip::next_change(&[&claude, &codex], now) {
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_secs((next - now) as u64));
    }
    let frame = style::card(ui);
    let width = (ui.available_width() - frame.total_margin().sum().x).max(0.0);
    let mut open = false;
    frame.show(ui, |ui| {
        ui.set_width(width);
        ui.vertical(|ui| {
            if let Some(link) = style::card_header(ui, "Allowances", Some("Details"), true) {
                open = link.clicked();
            }
            compact_provider(
                ui,
                chip::Agent::Claude,
                &claude,
                view.oauth.claude.source(now).is_some(),
                now,
            );
            compact_provider(
                ui,
                chip::Agent::Codex,
                &codex,
                view.oauth.codex.source(now).is_some(),
                now,
            );
            ui.add_space(2.0);
            ui.add(
                egui::Label::new(
                    egui::RichText::new("Official client readings · account not verified")
                        .size(11.0)
                        .color(style::palette(ui).muted),
                )
                .truncate(),
            )
            .on_hover_text(
                "Account not verified · subscription windows are not token or dollar balances.",
            );
        });
    });
    open
}

fn card(ui: &mut egui::Ui, agent: chip::Agent, source: &chip::Source, sign_in: bool, now: i64) {
    let p = style::palette(ui);
    ui.horizontal(|ui| {
        style::dot(
            ui,
            if agent == chip::Agent::Claude {
                style::CLAUDE
            } else {
                style::CODEX
            },
        );
        style::heading(
            ui,
            &format!("{} · Subscription allowances", agent.name()),
            15.0,
        );
    });
    if let Some(plan) = source.reading().and_then(|r| r.plan.as_deref()) {
        style::note(ui, format!("Plan: {plan}"));
    }
    style::note(
        ui,
        if sign_in {
            "Selected source: client sign-in"
        } else if agent == chip::Agent::Claude {
            "Selected source: Claude reporting launch"
        } else {
            "Selected source: installed Codex client"
        },
    );
    let panel = chip::summary::describe(agent, source, now, &chrono::Local);
    if let Some(updated) = panel.updated {
        style::note(ui, updated);
    }
    if let Some(stale) = panel.stale {
        style::note(ui, stale);
    }
    if let Some(failure) = panel.failure {
        ui.colored_label(p.red, failure);
    }
    match panel.body {
        chip::summary::Body::Message { text, hint, tone } => {
            ui.colored_label(
                if tone == chip::Tone::Failed {
                    p.red
                } else {
                    p.muted
                },
                text,
            );
            if let Some(hint) = hint {
                style::note(ui, hint);
            }
        }
        chip::summary::Body::Windows(rows) => {
            for (index, row) in rows.into_iter().enumerate() {
                if index > 0 {
                    ui.add_space(14.0);
                }
                window(ui, &row, None, None);
            }
        }
    }
    style::note(
        ui,
        "Account not verified · subscription windows are not token or dollar balances.",
    );
}

fn compact_provider(
    ui: &mut egui::Ui,
    agent: chip::Agent,
    source: &chip::Source,
    sign_in: bool,
    now: i64,
) {
    let panel = chip::summary::describe(agent, source, now, &chrono::Local);
    let selected = if sign_in {
        "client sign-in"
    } else if agent == chip::Agent::Claude {
        "Claude reporting launch"
    } else {
        "installed Codex client"
    };
    let mut metadata = format!("Selected source: {selected}");
    if let Some(plan) = source.reading().and_then(|r| r.plan.as_deref()) {
        metadata.push_str(&format!("\nPlan: {plan}"));
    }
    if let Some(updated) = &panel.updated {
        metadata.push_str(&format!("\n{updated}"));
    }
    if let Some(stale) = panel.stale {
        style::note(ui, format!("{} · {stale}", agent.name()));
    }
    if let Some(failure) = panel.failure {
        ui.colored_label(
            style::palette(ui).red,
            format!("{} · {failure}", agent.name()),
        );
    }
    match panel.body {
        chip::summary::Body::Windows(rows) => {
            for row in rows {
                ui.add_space(5.0);
                window(ui, &row, Some(agent), Some(&metadata));
            }
        }
        chip::summary::Body::Message { text, hint, tone } => {
            let color = if tone == chip::Tone::Failed {
                style::palette(ui).red
            } else {
                style::palette(ui).muted
            };
            ui.colored_label(color, format!("{} · {text}", agent.name()))
                .on_hover_text(metadata);
            if let Some(hint) = hint {
                style::note(ui, hint);
            }
        }
    }
}

fn window(
    ui: &mut egui::Ui,
    row: &chip::summary::Row,
    agent: Option<chip::Agent>,
    metadata: Option<&str>,
) {
    let p = style::palette(ui);
    if let Some(agent) = agent {
        ui.scope(|ui| {
            ui.spacing_mut().interact_size.y = 0.0;
            ui.spacing_mut().item_spacing.y = 6.0;
            compact_window(ui, row, agent, metadata.unwrap_or(""));
        });
        return;
    }
    ui.horizontal_wrapped(|ui| {
        let heading = match agent {
            Some(agent) => format!("{} · {}", agent.name(), row.name),
            None => row.name.clone(),
        };
        let response = ui.strong(heading);
        if let Some(metadata) = metadata {
            response.on_hover_text(metadata);
        }
        if let Some(reset) = &row.reset {
            style::note(ui, reset);
        }
    });
    let color = match row.tone {
        chip::Tone::Red => p.red,
        chip::Tone::Amber => p.amber,
        chip::Tone::Stale | chip::Tone::Unavailable => p.muted,
        _ => p.green,
    };
    if let Some(used) = row.used.filter(|_| row.tone != chip::Tone::Stale) {
        let (rect, _) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), 6.0), egui::Sense::hover());
        ui.painter().rect_filled(rect, 3.0, p.line);
        let remaining = ((100.0 - used) / 100.0).clamp(0.0, 1.0) as f32;
        if remaining > 0.0 {
            let fill = egui::Rect::from_min_size(
                rect.min,
                egui::vec2(rect.width() * remaining, rect.height()),
            );
            ui.painter().rect_filled(fill, 3.0, color);
        }
        ui.horizontal_wrapped(|ui| {
            ui.colored_label(
                color,
                format!("{} left · {}", chip::percent(100.0 - used), row.used_text),
            );
            style::note(ui, row.pace.as_deref().unwrap_or("Pace unavailable"));
        });
    } else {
        ui.colored_label(color, &row.used_text);
    }
    if row.reset.is_none() {
        style::note(ui, "Reset unavailable");
    }
}

fn compact_window(ui: &mut egui::Ui, row: &chip::summary::Row, agent: chip::Agent, metadata: &str) {
    let p = style::palette(ui);
    let width = ui.available_width();
    let gap = ui.spacing().item_spacing.x;
    let left = ((width - gap) * 0.53).max(0.0);
    let right = (width - gap - left).max(0.0);
    let heading = format!(
        "{} · {}",
        if agent == chip::Agent::Claude {
            "Claude"
        } else {
            "Codex"
        },
        row.name
    );
    ui.horizontal(|ui| {
        ui.allocate_ui_with_layout(
            egui::vec2(left, 0.0),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.add(egui::Label::new(egui::RichText::new(heading).strong()).truncate())
                    .on_hover_text(metadata);
            },
        );
        ui.allocate_ui_with_layout(
            egui::vec2(right, 0.0),
            egui::Layout::right_to_left(egui::Align::Center),
            |ui| {
                if let Some(reset) = &row.reset_short {
                    ui.add(
                        egui::Label::new(egui::RichText::new(reset).size(12.0).color(p.muted))
                            .truncate(),
                    )
                    .on_hover_text(row.reset.as_deref().unwrap_or(reset));
                }
            },
        );
    });
    let color = match row.tone {
        chip::Tone::Red => p.red,
        chip::Tone::Amber => p.amber,
        chip::Tone::Stale | chip::Tone::Unavailable => p.muted,
        _ => p.green,
    };
    if let Some(used) = row.used.filter(|_| row.tone != chip::Tone::Stale) {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 6.0), egui::Sense::hover());
        ui.painter().rect_filled(rect, 3.0, p.line);
        let remaining = ((100.0 - used) / 100.0).clamp(0.0, 1.0) as f32;
        if remaining > 0.0 {
            ui.painter().rect_filled(
                egui::Rect::from_min_size(
                    rect.min,
                    egui::vec2(rect.width() * remaining, rect.height()),
                ),
                3.0,
                color,
            );
        }
        ui.horizontal(|ui| {
            ui.allocate_ui_with_layout(
                egui::vec2(left, 0.0),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    ui.colored_label(color, format!("{} left", chip::percent(100.0 - used)))
                        .on_hover_text(&row.used_text);
                },
            );
            ui.allocate_ui_with_layout(
                egui::vec2(right, 0.0),
                egui::Layout::right_to_left(egui::Align::Center),
                |ui| {
                    if let Some(pace) = &row.pace_short {
                        ui.add(
                            egui::Label::new(egui::RichText::new(pace).size(12.0).color(p.muted))
                                .truncate(),
                        )
                        .on_hover_text(row.pace.as_deref().unwrap_or(pace));
                    }
                },
            );
        });
    } else {
        ui.colored_label(color, &row.used_text);
    }
}
