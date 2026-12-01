//! What the summary under the chip says for one agent: a header with when it was read, then each
//! window with its use, reset and pace — or, before there is a reading, why there is none.

use super::{Agent, Allowance, Named, STALE_AFTER, Source, Tone, clock, percent, tone_of};
use chrono::TimeZone;
use std::fmt::Display;

/// A used share within this many points of the elapsed share is on track.
const PACE_MARGIN: f64 = 5.0;

#[derive(Clone, Debug, PartialEq)]
pub(in crate::usage) struct Panel {
    /// «Updated …», when there is a reading.
    pub(in crate::usage) updated: Option<String>,
    /// How old the reading is, once it is stale.
    pub(in crate::usage) stale: Option<String>,
    /// Why the last read did not replace the reading shown. Kept apart from staleness, so an old
    /// reading whose refresh failed says both.
    pub(in crate::usage) failure: Option<String>,
    pub(in crate::usage) body: Body,
}

#[derive(Clone, Debug, PartialEq)]
pub(in crate::usage) enum Body {
    /// No windows to show: what the state is and, where known, what happens next.
    Message {
        text: String,
        hint: Option<String>,
        tone: Tone,
    },
    Windows(Vec<Row>),
}

#[derive(Clone, Debug, PartialEq)]
pub(in crate::usage) struct Row {
    pub(in crate::usage) name: String,
    /// The share for the bar; none where the figure is unknown.
    pub(in crate::usage) used: Option<f64>,
    pub(in crate::usage) used_text: String,
    pub(in crate::usage) reset: Option<String>,
    pub(in crate::usage) reset_short: Option<String>,
    pub(in crate::usage) pace: Option<String>,
    pub(in crate::usage) pace_short: Option<String>,
    pub(in crate::usage) tone: Tone,
}

fn message(text: &str, hint: Option<String>, tone: Tone) -> Panel {
    Panel {
        updated: None,
        stale: None,
        failure: None,
        body: Body::Message {
            text: text.into(),
            hint,
            tone,
        },
    }
}

pub(in crate::usage) fn describe<Tz: TimeZone>(
    agent: Agent,
    source: &Source,
    now: i64,
    zone: &Tz,
) -> Panel
where
    Tz::Offset: Display,
{
    let reading = match source {
        Source::Unsupported => {
            return message(
                "Allowances are not available on this platform.",
                None,
                Tone::Unavailable,
            );
        }
        // Claude has no reads to turn on: its figures come from a launch made with reporting.
        Source::Off if agent == Agent::Claude => {
            return message(
                "Claude's allowance comes from a reporting launch.",
                Some("Start Claude Code with reporting from AI usage.".into()),
                Tone::Unavailable,
            );
        }
        Source::Off => {
            return message(
                "Allowance reads are off.",
                Some("Turn them on in AI usage.".into()),
                Tone::Unavailable,
            );
        }
        Source::Waiting(hint) => {
            return message(
                "Waiting for the first reading.",
                Some(hint.clone()),
                Tone::Unavailable,
            );
        }
        #[cfg(any(test, target_os = "linux"))]
        Source::Ended(hint) => {
            return message(
                "The launch that reported it has ended.",
                Some(hint.clone()),
                Tone::Unavailable,
            );
        }
        Source::Failed(why) => {
            let text = format!("Could not read {} allowances.", agent.name());
            return message(&text, Some(why.clone()), Tone::Failed);
        }
        Source::Read(reading) => reading,
    };
    let age = now - reading.observed_at;
    let stale = reading.stale || age > STALE_AFTER;
    let stale_note =
        (age > STALE_AFTER).then(|| format!("Stale · no new reading for {}", duration(age)));
    let body = if reading.windows.is_empty() {
        Body::Message {
            text: "No windows reported yet.".into(),
            hint: None,
            tone: Tone::Unavailable,
        }
    } else {
        Body::Windows(
            reading
                .windows
                .iter()
                .map(|named| row(named, stale, reading.observed_at, now, zone))
                .collect(),
        )
    };
    Panel {
        updated: Some(format!("Updated {}", ago(age))),
        stale: stale_note,
        failure: reading.last_failure.clone(),
        body,
    }
}

fn row<Tz: TimeZone>(named: &Named, stale: bool, observed_at: i64, now: i64, zone: &Tz) -> Row
where
    Tz::Offset: Display,
{
    let Allowance {
        used,
        resets_at,
        expired,
    } = named.window;
    let unknown = |text: &str| Row {
        name: named.name.clone(),
        used: None,
        used_text: text.into(),
        reset: None,
        reset_short: None,
        pace: None,
        pace_short: None,
        tone: Tone::Unavailable,
    };
    if expired {
        return unknown("Reset, not read since");
    }
    let Some(used) = used else {
        return unknown("Usage not reported");
    };
    let reset = resets_at.and_then(|at| {
        let when = clock(at, now, zone)?;
        // «at» reads with a bare time; a weekday already says when.
        let at_time = if when.contains(' ') { "" } else { "at " };
        Some(format!(
            "Resets {at_time}{when} (in {})",
            duration(at - now)
        ))
    });
    let pace = resets_at.and_then(|at| pace(named.length, used, at, observed_at));
    Row {
        name: named.name.clone(),
        used: Some(used),
        used_text: format!("{} used", percent(used)),
        reset,
        reset_short: resets_at.map(|at| format!("Resets in {}", duration(at - now))),
        pace: pace.as_ref().map(|(full, _)| full.clone()),
        pace_short: pace.map(|(_, short)| short),
        tone: if stale { Tone::Stale } else { tone_of(used) },
    }
}

/// Whether the window is being used faster than its time runs — the used share against the share
/// of the window already gone — and, at that rate, whether it lasts to its reset.
fn pace(length: i64, used: f64, resets_at: i64, observed_at: i64) -> Option<(String, String)> {
    if length <= 0 || used >= 100.0 {
        return None;
    }
    let left = (resets_at - observed_at).clamp(0, length);
    let gone = length - left;
    let elapsed = gone as f64 * 100.0 / length as f64;
    // Classified on the figure it prints, so «on track» and «ahead (+5%)» never share one.
    let delta = (used - elapsed).round();
    let (mut text, mut short) = if delta.abs() <= PACE_MARGIN {
        ("Pace: on track".to_owned(), "On track".to_owned())
    } else if delta > 0.0 {
        (
            format!("Pace: ahead (+{delta}%)"),
            "Ahead of pace".to_owned(),
        )
    } else {
        (
            format!("Pace: behind (−{}%)", -delta),
            "Under pace".to_owned(),
        )
    };
    if gone > 0 && used > 0.0 {
        let to_full = ((100.0 - used) * gone as f64 / used) as i64;
        if to_full < left {
            text.push_str(&format!(" · may run out in ~{}", duration(to_full)));
            short = format!("Runs out in ~{}", duration(to_full));
        } else {
            text.push_str(" · lasts to reset");
        }
    }
    Some((text, short))
}

/// How long ago, as the header says it.
fn ago(seconds: i64) -> String {
    if seconds < 60 {
        "just now".into()
    } else {
        format!("{} ago", duration(seconds))
    }
}

/// A span in its two largest units: «3h 53m», «3d 20h», «42m».
pub(in crate::usage) fn duration(seconds: i64) -> String {
    let minutes = seconds.max(0) / 60;
    let (days, hours, minutes) = (minutes / 1440, minutes / 60 % 24, minutes % 60);
    if days > 0 {
        format!("{days}d {hours}h")
    } else if hours > 0 {
        format!("{hours}h {minutes}m")
    } else {
        format!("{minutes}m")
    }
}
