//! Subscription allowances read the way the providers' own tools read them (D135): the sign-in
//! each client keeps on disk, used read-only, sent only to that provider's own usage endpoint.
//!
//! D135 keeps credential values in the read worker and outgoing request, never in the view.
//! Renewal belongs to the client that owns the file; an expired or refused sign-in asks the
//! person to use that client again.

use super::chip::{Agent, Allowance, FIVE_HOURS, Named, Reading, WEEK};
use serde_json::Value;
use std::{
    path::PathBuf,
    sync::atomic::{AtomicBool, Ordering},
    time::Instant,
};

mod credentials;
mod http;
use credentials::SignIn;
pub(super) use credentials::{Owner, configured_path};
#[cfg(test)]
use credentials::{read_sign_in, sign_in_path};
use http::{Https, Transport};
#[cfg(test)]
use std::{ffi::OsString, time::Duration};

mod feed;
pub(super) use feed::Feeds;

/// Both endpoints are fixed: a configurable base URL would be a way to send the token elsewhere.
const CODEX_URL: &str = "https://chatgpt.com/backend-api/wham/usage";

pub(crate) fn codex_sign_in_description() -> String {
    let file = match configured_path(Agent::Codex) {
        Ok(Some(path)) => path.display().to_string(),
        Ok(None) => "an unavailable sign-in location".into(),
        Err(_) => "an invalid configured sign-in location".into(),
    };
    format!(
        "Reads {file} without changing it and sends its sign-in token only to chatgpt.com to ask for this account's allowance. The token is never renewed or saved by Ivy."
    )
}

const CLAUDE_URL: &str = "https://api.anthropic.com/api/oauth/usage";
/// Without a Retry-After, a refused-for-load request waits a whole cadence.
const BACK_OFF: u64 = 5 * 60;

/// A sign-in token. It has no `Display`, and its `Debug` says nothing about it.
pub(super) struct Secret(String);

impl std::fmt::Debug for Secret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Secret(redacted)")
    }
}

/// Why a read gave no reading. Each has one fixed sentence: nothing a file or a server said is
/// ever quoted, so no token can reach the screen through an error.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Problem {
    /// Expired, or refused by the provider: only its owner can renew it.
    SignIn,
    Profile,
    Unreadable,
    /// The provider asked to wait this many seconds.
    Busy(u64),
    Unreachable,
    Unexpected,
    NoWindows,
}

impl Problem {
    pub(super) fn text(self, agent: Agent) -> &'static str {
        match (self, agent) {
            (Self::Profile, _) => "The configured profile must use an absolute directory path.",
            (Self::SignIn, Agent::Claude) => "Sign in again by using Claude.",
            (Self::SignIn, Agent::Codex) => "Sign in again by using Codex.",
            (Self::Unreadable, Agent::Claude) => "Could not read Claude's sign-in file.",
            (Self::Unreadable, Agent::Codex) => "Could not read Codex's sign-in file.",
            (Self::Busy(_), _) => "The provider asked to wait; Ivy will try later.",
            (Self::Unreachable, _) => "The provider's usage service could not be reached.",
            (Self::Unexpected, _) => "The provider answered in a shape Ivy does not know.",
            (Self::NoWindows, _) => "The provider reported no allowance windows.",
        }
    }
}

/// A server string Ivy paints or sends back as a header.
fn valid(text: &str) -> bool {
    !text.trim().is_empty() && text.len() <= 128 && !text.chars().any(char::is_control)
}

/// Asks `agent`'s own usage endpoint with `sign_in`, which is consumed by the request.
fn fetch(
    agent: Agent,
    sign_in: SignIn,
    transport: &dyn Transport,
    now: i64,
) -> Result<Reading, Problem> {
    if sign_in.expired(now) {
        return Err(Problem::SignIn);
    }
    let mut headers = vec![
        ("Authorization", format!("Bearer {}", sign_in.token.0)),
        ("Accept", "application/json".to_owned()),
        ("User-Agent", format!("Ivy/{}", env!("CARGO_PKG_VERSION"))),
    ];
    let url = match agent {
        Agent::Codex => {
            if let Some(account) = &sign_in.account {
                headers.push(("ChatGPT-Account-Id", account.clone()));
            }
            CODEX_URL
        }
        Agent::Claude => {
            headers.push(("anthropic-beta", "oauth-2025-04-20".to_owned()));
            CLAUDE_URL
        }
    };
    let (status, retry_after, body) = transport
        .get(url, &headers)
        .map_err(|()| Problem::Unreachable)?;
    drop(headers);
    match status {
        200 => match agent {
            Agent::Codex => {
                let root: Value = serde_json::from_str(&body).map_err(|_| Problem::Unexpected)?;
                if !sign_in.accepts_identity(&root) {
                    return Err(Problem::SignIn);
                }
                parse_codex(&body, now)
            }
            Agent::Claude => parse_claude(&body, now),
        },
        401 | 403 => Err(Problem::SignIn),
        429 => Err(Problem::Busy(retry_after.unwrap_or(BACK_OFF))),
        _ => Err(Problem::Unreachable),
    }
}

/// A used share as reported, or none when it is missing or out of range: never 0 %.
fn share(value: &Value) -> Option<f64> {
    value
        .as_f64()
        .filter(|used| used.is_finite() && (0.0..=100.0).contains(used))
}

fn window_name(length: i64) -> String {
    match length {
        FIVE_HOURS => "5-hour session".into(),
        WEEK => "Weekly".into(),
        _ => format!("{}-minute window", length / 60),
    }
}

/// `wham/usage`: `rate_limit` with a primary and a secondary window, each with `used_percent`,
/// `reset_at` and `limit_window_seconds`, then any `additional_rate_limits` by name.
pub(super) fn parse_codex(body: &str, now: i64) -> Result<Reading, Problem> {
    let root: Value = serde_json::from_str(body).map_err(|_| Problem::Unexpected)?;
    let windows_of = |limit: &Value, prefix: Option<&str>| {
        let mut found: Vec<Named> = ["primary_window", "secondary_window"]
            .iter()
            .filter_map(|slot| {
                let window = &limit[*slot];
                let length = window["limit_window_seconds"].as_i64().filter(|s| *s > 0)?;
                let resets_at = window["reset_at"].as_i64().filter(|at| *at > 0);
                let name = window_name(length);
                Some(Named {
                    name: prefix
                        .map_or_else(|| name.clone(), |prefix| format!("{prefix} · {name}")),
                    length,
                    extra: prefix.is_some(),
                    window: Allowance {
                        used: share(&window["used_percent"]),
                        resets_at,
                        expired: resets_at.is_some_and(|at| at <= now),
                    },
                })
            })
            .collect();
        found.sort_by_key(|named| named.length);
        found
    };
    let mut windows = windows_of(&root["rate_limit"], None);
    for extra in root["additional_rate_limits"]
        .as_array()
        .into_iter()
        .flatten()
    {
        let name = extra["limit_name"].as_str().filter(|name| valid(name));
        windows.extend(windows_of(
            &extra["rate_limit"],
            Some(name.unwrap_or("Other")),
        ));
    }
    if windows.is_empty() {
        return Err(Problem::NoWindows);
    }
    Ok(Reading {
        observed_at: now,
        windows,
        plan: root["plan_type"]
            .as_str()
            .filter(|plan| valid(plan))
            .map(plan_label),
        ..Reading::default()
    })
}

/// `api/oauth/usage`: `five_hour` and `seven_day`, then the model-specific weeks, each with a
/// `utilization` share and an RFC 3339 `resets_at`.
pub(super) fn parse_claude(body: &str, now: i64) -> Result<Reading, Problem> {
    let root: Value = serde_json::from_str(body).map_err(|_| Problem::Unexpected)?;
    if !root.is_object() {
        return Err(Problem::Unexpected);
    }
    let windows: Vec<Named> = [
        ("five_hour", "5-hour session", FIVE_HOURS),
        ("seven_day", "Weekly", WEEK),
        ("seven_day_sonnet", "Sonnet · Weekly", WEEK),
        ("seven_day_opus", "Opus · Weekly", WEEK),
    ]
    .into_iter()
    .filter_map(|(key, name, length)| {
        let window = root.get(key).filter(|window| window.is_object())?;
        let resets_at = window["resets_at"]
            .as_str()
            .and_then(|at| chrono::DateTime::parse_from_rfc3339(at).ok())
            .map(|at| at.timestamp());
        Some(Named {
            name: name.into(),
            length,
            extra: !matches!(key, "five_hour" | "seven_day"),
            window: Allowance {
                used: share(&window["utilization"]),
                resets_at,
                expired: resets_at.is_some_and(|at| at <= now),
            },
        })
    })
    .collect();
    if windows.is_empty() {
        return Err(Problem::NoWindows);
    }
    Ok(Reading {
        observed_at: now,
        windows,
        ..Reading::default()
    })
}

fn plan_label(plan: &str) -> String {
    let mut chars = plan.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}

/// A completed worker result. Only its one-way owner witness can leave the worker with it.
#[derive(Debug)]
pub(super) struct Outcome {
    pub(super) owner: Option<Owner>,
    pub(super) result: Result<Option<Reading>, Problem>,
}

impl Outcome {
    #[cfg(test)]
    pub(super) fn from_test_result(result: Result<Option<Reading>, Problem>) -> Self {
        Self {
            owner: Some(Owner::fixture("stub")),
            result,
        }
    }
}

pub(super) fn read_cancelled(
    agent: Agent,
    path: Result<Option<PathBuf>, Problem>,
    now: i64,
    cancelled: &AtomicBool,
) -> Outcome {
    read_using(agent, path, now, cancelled, &Https)
}

fn read_using(
    agent: Agent,
    path: Result<Option<PathBuf>, Problem>,
    now: i64,
    cancelled: &AtomicBool,
    transport: &dyn Transport,
) -> Outcome {
    let without_owner = |result| Outcome {
        owner: None,
        result,
    };
    if cancelled.load(Ordering::Relaxed) {
        return without_owner(Err(Problem::Unreachable));
    }
    let path = match path {
        Ok(Some(path)) => path,
        Ok(None) => return without_owner(Ok(None)),
        Err(problem) => return without_owner(Err(problem)),
    };
    let sign_in = match credentials::load(agent, &path) {
        Ok(Some(sign_in)) => sign_in,
        Ok(None) => return without_owner(Ok(None)),
        Err(problem) => return without_owner(Err(problem)),
    };
    let owner = sign_in.owner.clone();
    if cancelled.load(Ordering::Relaxed) {
        return Outcome {
            owner: Some(owner),
            result: Err(Problem::Unreachable),
        };
    }
    let started = Instant::now();
    let result = fetch(agent, sign_in, transport, now).map(Some);
    if cancelled.load(Ordering::Relaxed) {
        return Outcome {
            owner: Some(owner),
            result: Err(Problem::Unreachable),
        };
    }
    let ended_at = now.saturating_add(started.elapsed().as_secs().min(i64::MAX as u64) as i64);
    // D135 checks ownership at read boundaries; this is deliberately not an account watcher.
    match credentials::load(agent, &path) {
        Ok(Some(current)) if current.owner == owner => Outcome {
            owner: Some(owner),
            result: if current.expired(ended_at) {
                Err(Problem::SignIn)
            } else {
                result
            },
        },
        Ok(Some(current)) => Outcome {
            owner: Some(current.owner),
            result: Err(Problem::SignIn),
        },
        Ok(None) => without_owner(Err(Problem::SignIn)),
        Err(problem) => without_owner(Err(problem)),
    }
}

#[cfg(test)]
mod display_tests;
#[cfg(test)]
mod tests;

#[cfg(test)]
#[test]
fn revoked_production_entry_rejects_an_unresolved_profile() {
    let outcome = read_cancelled(
        Agent::Codex,
        Err(Problem::Profile),
        0,
        &AtomicBool::new(true),
    );
    assert_eq!(outcome.owner, None);
    assert_eq!(outcome.result.err(), Some(Problem::Unreachable));
}
