//! Presentation choices never grant a source permission (D137).
use super::{Agent, FIVE_HOURS, Item, STALE_AFTER, Source, Tone};
use crate::settings::{BarItem, PercentMode, Usage};
use chrono::TimeZone;
use std::fmt::Display;

pub(super) fn percent(used: f64, mode: PercentMode) -> String {
    match mode {
        PercentMode::Used => super::percent(used),
        PercentMode::Left => format!("{} left", super::percent(100.0 - used)),
    }
}
pub(in crate::usage) fn demand(preferences: Usage) -> [bool; 2] {
    let items = preferences.bar_items;
    [
        items.contains(BarItem::Claude5h)
            || items.contains(BarItem::Reset)
            || items.contains(BarItem::ClaudeWeekly),
        items.contains(BarItem::Codex5h),
    ]
}
pub(super) fn selected<Tz: TimeZone>(
    claude: &Source,
    codex: &Source,
    now: i64,
    zone: &Tz,
    preferences: Usage,
    template: bool,
) -> Vec<Item>
where
    Tz::Offset: Display,
{
    let originals = if template {
        super::templates(claude, codex)
    } else {
        super::items(claude, codex, now, zone)
    };
    let mut out = Vec::new();
    for mut item in originals {
        let choice = match item.agent {
            Agent::Claude if item.label == "5h" => BarItem::Claude5h,
            Agent::Claude => BarItem::ClaudeWeekly,
            Agent::Codex => BarItem::Codex5h,
        };
        if choice == BarItem::Claude5h
            && !preferences.bar_items.contains(choice)
            && preferences.bar_items.contains(BarItem::Reset)
        {
            out.push(reset(claude, now, zone, template));
            continue;
        }
        if !preferences.bar_items.contains(choice) {
            continue;
        }
        if choice == BarItem::Claude5h
            && !preferences.bar_items.contains(BarItem::Reset)
            && item.tone != Tone::Red
        {
            item.suffix = None;
        }
        if template {
            item.value = if preferences.percent == PercentMode::Left {
                "100% left"
            } else {
                "100%"
            }
            .into();
        } else if matches!(item.tone, Tone::Normal | Tone::Amber | Tone::Red) {
            let source = if item.agent == Agent::Claude {
                claude
            } else {
                codex
            };
            let length = if choice == BarItem::ClaudeWeekly {
                super::WEEK
            } else {
                super::spans(item.agent, source)[0].1
            };
            if let Some(used) = source
                .reading()
                .and_then(|r| r.window(length))
                .and_then(|w| w.used)
            {
                item.value = percent(used, preferences.percent);
            }
        }
        out.push(item);
    }
    out
}
fn reset<Tz: TimeZone>(source: &Source, now: i64, zone: &Tz, template: bool) -> Item
where
    Tz::Offset: Display,
{
    let mut result = Item {
        agent: Agent::Claude,
        label: String::new(),
        value: "—".into(),
        suffix: None,
        tone: Tone::Unavailable,
    };
    if template {
        result.value = "Wed 88:88".into();
        return result;
    }
    match source {
        Source::Read(reading) if reading.stale || now - reading.observed_at > STALE_AFTER => {
            result.tone = Tone::Stale
        }
        Source::Read(reading) => {
            if let Some(window) = reading.window(FIVE_HOURS).filter(|window| !window.expired)
                && let Some(time) = window.resets_at.and_then(|at| super::clock(at, now, zone))
            {
                result.value = time;
                result.tone = window.used.map_or(Tone::Normal, super::tone_of);
            }
        }
        Source::Failed(_) => {
            result.value = "!".into();
            result.tone = Tone::Failed;
        }
        _ => {}
    }
    result
}
pub(super) fn has_dot(items: &[Item], index: usize) -> bool {
    !items[index].label.is_empty()
        && (index == 0
            || items[index - 1].agent != items[index].agent
            || items[index - 1].label.is_empty())
}
pub(super) fn width(
    items: &[Item],
    preferences: Usage,
    measure: &mut impl FnMut(&str) -> f32,
) -> f32 {
    let mut width = super::width(items, measure);
    if !preferences.bar_items.contains(BarItem::AgentDot) {
        width -= (0..items.len()).filter(|i| has_dot(items, *i)).count() as f32
            * (super::DOT + super::DOT_GAP);
    }
    width
}
pub(super) fn summary(panel: &mut super::summary::Panel, mode: PercentMode) {
    if let super::summary::Body::Windows(rows) = &mut panel.body {
        for row in rows {
            if let Some(used) = row.used {
                row.used_text = match mode {
                    PercentMode::Used => format!("{} used", super::percent(used)),
                    PercentMode::Left => percent(used, mode),
                };
            }
        }
    }
}

#[cfg(test)]
mod tests;
