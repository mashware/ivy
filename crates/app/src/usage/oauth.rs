//! Subscription allowances read the way the providers' own tools read them (D135): the sign-in
//! each client keeps on disk, used read-only, sent only to that provider's own usage endpoint.
//!
//! The token never leaves a worker thread's stack: it is read, put in one request's Authorization
//! header and dropped. It is never renewed, written, cached, logged or quoted in an error — every
//! failure is a fixed sentence — and an expired or refused one fails closed with «sign in again»,
//! because renewing it would race the client that owns the file.

use super::chip::{Agent, Allowance, FIVE_HOURS, Named, Reading, WEEK};
use serde_json::Value;
use std::{
    ffi::OsString,
    io::Read,
    path::{Path, PathBuf},
    time::Duration,
};

mod feed;
pub(super) use feed::Feeds;

/// Both endpoints are fixed: a configurable base URL would be a way to send the token elsewhere.
const CODEX_URL: &str = "https://chatgpt.com/backend-api/wham/usage";
const CLAUDE_URL: &str = "https://api.anthropic.com/api/oauth/usage";
const MAX_BODY: u64 = 1 << 20;
const MAX_FILE: u64 = 1 << 20;
/// Without a Retry-After, a refused-for-load request waits a whole cadence.
const BACK_OFF: u64 = 5 * 60;

/// A sign-in token. It has no `Display`, and its `Debug` says nothing about it.
pub(super) struct Secret(String);

impl std::fmt::Debug for Secret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Secret(redacted)")
    }
}

#[derive(Debug)]
pub(super) struct SignIn {
    token: Secret,
    /// Codex's account, which selects the workspace the usage is asked for.
    account: Option<String>,
}

/// Why a read gave no reading. Each has one fixed sentence: nothing a file or a server said is
/// ever quoted, so no token can reach the screen through an error.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Problem {
    /// Expired, or refused by the provider: only its owner can renew it.
    SignIn,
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

/// Where each client keeps its sign-in: `CODEX_HOME` or `~/.codex` for Codex, and
/// `CLAUDE_CONFIG_DIR` or `~/.claude` for Claude Code.
pub(super) fn sign_in_path(
    agent: Agent,
    var: impl Fn(&str) -> Option<OsString>,
    home: Option<&Path>,
) -> Option<PathBuf> {
    let (variable, folder, file) = match agent {
        Agent::Codex => ("CODEX_HOME", ".codex", "auth.json"),
        Agent::Claude => ("CLAUDE_CONFIG_DIR", ".claude", ".credentials.json"),
    };
    let root = var(variable)
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| home.map(|home| home.join(folder)))?;
    Some(root.join(file))
}

/// Reads the sign-in at `path`, never writing it. `None` when there is none to read — no file,
/// or a login with an API key — so the caller falls back to the client's own read.
pub(super) fn read_sign_in(agent: Agent, path: &Path, now: i64) -> Result<Option<SignIn>, Problem> {
    let file = match std::fs::File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err(Problem::Unreadable),
    };
    let mut bytes = Vec::new();
    file.take(MAX_FILE + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| Problem::Unreadable)?;
    // Parsed untyped on purpose: a typed decoder's error quotes the value it choked on.
    let root: Value = serde_json::from_slice(&bytes).map_err(|_| Problem::Unreadable)?;
    let (token, account, expires_at) = match agent {
        Agent::Codex => {
            let tokens = &root["tokens"];
            let token = text(&tokens["access_token"]).or_else(|| text(&tokens["accessToken"]));
            let account = text(&tokens["account_id"]).or_else(|| text(&tokens["accountId"]));
            let expires = token.as_deref().and_then(jwt_expiry);
            (token, account, expires)
        }
        Agent::Claude => {
            let oauth = &root["claudeAiOauth"];
            let expires = oauth["expiresAt"].as_i64().map(|millis| millis / 1000);
            (text(&oauth["accessToken"]), None, expires)
        }
    };
    let Some(token) = token else {
        return Ok(None);
    };
    // An expired token is not sent: the provider would refuse it, and renewing it is its owner's.
    if expires_at.is_some_and(|at| at <= now) {
        return Err(Problem::SignIn);
    }
    Ok(Some(SignIn {
        token: Secret(token),
        account: account.filter(|account| valid(account)),
    }))
}

fn text(value: &Value) -> Option<String> {
    value
        .as_str()
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(str::to_owned)
}

/// A server string Ivy paints or sends back as a header.
fn valid(text: &str) -> bool {
    !text.trim().is_empty() && text.len() <= 128 && !text.chars().any(char::is_control)
}

/// The `exp` claim of a JWT access token, unverified: it only decides whether to send it.
fn jwt_expiry(token: &str) -> Option<i64> {
    use base64::Engine;
    let payload = token.split('.').nth(1)?;
    let bytes = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(payload.trim_end_matches('='))
        .ok()?;
    serde_json::from_slice::<Value>(&bytes).ok()?["exp"].as_i64()
}

/// One GET. A transport hands back the status, Retry-After and body, and nothing else.
pub(super) trait Transport {
    fn get(&self, url: &str, headers: &[(&str, String)]) -> Result<(u16, Option<u64>, String), ()>;
}

pub(super) struct Https;

impl Transport for Https {
    fn get(&self, url: &str, headers: &[(&str, String)]) -> Result<(u16, Option<u64>, String), ()> {
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(15)))
            .max_redirects(0)
            .http_status_as_error(false)
            .build()
            .into();
        let mut request = agent.get(url);
        for (name, value) in headers {
            request = request.header(*name, value);
        }
        // The error is dropped unformatted: it is never shown, so it can quote nothing.
        let mut response = request.call().map_err(|_| ())?;
        let status = response.status().as_u16();
        let retry_after = response
            .headers()
            .get("retry-after")
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.trim().parse().ok());
        let mut body = String::new();
        response
            .body_mut()
            .as_reader()
            .take(MAX_BODY)
            .read_to_string(&mut body)
            .map_err(|_| ())?;
        Ok((status, retry_after, body))
    }
}

/// Asks `agent`'s own usage endpoint with `sign_in`, which is consumed by the request.
pub(super) fn fetch(
    agent: Agent,
    sign_in: SignIn,
    transport: &dyn Transport,
    now: i64,
) -> Result<Reading, Problem> {
    let mut headers = vec![
        ("Authorization", format!("Bearer {}", sign_in.token.0)),
        ("Accept", "application/json".to_owned()),
        ("User-Agent", format!("Ivy/{}", env!("CARGO_PKG_VERSION"))),
    ];
    let url = match agent {
        Agent::Codex => {
            if let Some(account) = sign_in.account {
                headers.push(("ChatGPT-Account-Id", account));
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
            Agent::Codex => parse_codex(&body, now),
            Agent::Claude => parse_claude(&body, now),
        },
        401 | 403 => Err(Problem::SignIn),
        429 => Err(Problem::Busy(retry_after.unwrap_or(BACK_OFF).min(3600))),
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

/// Reads `agent`'s sign-in and asks for its usage, on the calling (worker) thread. `Ok(None)`:
/// there is no sign-in to read, and the client's own read is the fallback.
#[cfg_attr(test, allow(dead_code))]
pub(super) fn read(
    agent: Agent,
    path: Option<PathBuf>,
    now: i64,
) -> Result<Option<Reading>, Problem> {
    let Some(path) = path else {
        return Ok(None);
    };
    let Some(sign_in) = read_sign_in(agent, &path, now)? else {
        return Ok(None);
    };
    fetch(agent, sign_in, &Https, now).map(Some)
}

#[cfg(test)]
mod tests;
