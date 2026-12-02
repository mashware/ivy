//! Private producer frames; launch credentials must not enter diagnostic output.
use serde::Deserialize;
use serde_json::{Value, value::RawValue};

pub mod lease;
#[cfg(test)]
mod tests;

pub const MAX_REQUEST: usize = 64 * 1024;
pub const MAX_DOCUMENT: usize = 48 * 1024;
pub const MAX_SEQUENCE: u64 = 9_007_199_254_740_991;

#[derive(Clone)]
pub enum Request {
    Attach {
        v: u8,
        token: String,
        session: String,
    },
    Update {
        v: u8,
        generation: String,
        sequence: u64,
        outcome: Outcome,
        document: Option<Box<RawValue>>,
    },
    Watch {
        v: u8,
        watch_token: String,
    },
}

impl Request {
    pub fn parse(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() > MAX_REQUEST {
            return Err("Gentle request is too large".into());
        }
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Envelope {
            tool: String,
            v: u8,
            token: Option<String>,
            session: Option<String>,
            generation: Option<String>,
            sequence: Option<u64>,
            outcome: Option<Outcome>,
            document: Option<Box<RawValue>>,
            watch_token: Option<String>,
        }
        let envelope: Envelope =
            serde_json::from_slice(bytes).map_err(|_| "invalid Gentle request")?;
        let value: Value = serde_json::from_slice(bytes).map_err(|_| "invalid Gentle request")?;
        let fields = value.as_object().ok_or("invalid Gentle request")?;
        let allowed: &[&str] = match envelope.tool.as_str() {
            "gentle_attach" => &["tool", "v", "token", "session"],
            "gentle_update" => &["tool", "v", "generation", "sequence", "outcome", "document"],
            "gentle_watch" => &["tool", "v", "watch_token"],
            _ => return Err("unsupported Gentle operation".into()),
        };
        if fields.keys().any(|k| !allowed.contains(&k.as_str())) {
            return Err("unexpected Gentle field".into());
        }
        let request = match envelope.tool.as_str() {
            "gentle_attach" => Self::Attach {
                v: envelope.v,
                token: envelope.token.ok_or("missing Gentle token")?,
                session: envelope.session.ok_or("missing Gentle session")?,
            },
            "gentle_update" => Self::Update {
                v: envelope.v,
                generation: envelope.generation.ok_or("missing Gentle generation")?,
                sequence: envelope.sequence.ok_or("missing Gentle sequence")?,
                outcome: envelope.outcome.ok_or("missing Gentle outcome")?,
                document: envelope.document,
            },
            _ => Self::Watch {
                v: envelope.v,
                watch_token: envelope.watch_token.ok_or("missing Gentle watch token")?,
            },
        };
        match &request {
            Self::Attach { v, token, session } => {
                version(*v)?;
                credential(token)?;
                if session.is_empty()
                    || session.len() > 256
                    || session.chars().any(char::is_control)
                {
                    return Err("invalid Gentle session".into());
                }
            }
            Self::Update {
                v,
                generation,
                sequence,
                outcome,
                document,
            } => {
                version(*v)?;
                credential(generation)?;
                if *sequence == 0 || *sequence > MAX_SEQUENCE {
                    return Err("invalid Gentle sequence".into());
                }
                if *outcome == Outcome::Snapshot {
                    validate_document(
                        document
                            .as_ref()
                            .ok_or("Gentle snapshot requires document")?
                            .get(),
                    )?;
                } else if document.is_some()
                    || serde_json::from_slice::<Value>(bytes)
                        .ok()
                        .is_some_and(|v| v.get("document").is_some())
                {
                    return Err("Gentle lifecycle update forbids document".into());
                }
            }
            Self::Watch { v, watch_token } => {
                version(*v)?;
                credential(watch_token)?;
            }
        }
        Ok(request)
    }
}

fn version(v: u8) -> Result<(), String> {
    if v == 1 {
        Ok(())
    } else {
        Err("unsupported Gentle protocol".into())
    }
}
pub fn credential(value: &str) -> Result<(), String> {
    if value.len() == 64
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    {
        Ok(())
    } else {
        Err("invalid Gentle credential".into())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Snapshot,
    MissingService,
    UnsupportedService,
    Unavailable,
    Ended,
    Detach,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Reason {
    Disabled,
    Replaced,
    Closed,
    Failed,
}

pub fn validate_document(text: &str) -> Result<(), String> {
    if text.len() > MAX_DOCUMENT {
        return Err("Gentle document is too large".into());
    }
    let value: Value = serde_json::from_str(text).map_err(|_| "invalid Gentle document")?;
    let doc = value
        .as_object()
        .ok_or("Gentle document must be an object")?;
    if doc.keys().any(|k| {
        ![
            "v",
            "updated_at",
            "phase",
            "header",
            "stale_after_minutes",
            "attention",
            "lines",
        ]
        .contains(&k.as_str())
    }) || doc.get("v") != Some(&Value::from(1))
        || doc.get("phase").and_then(Value::as_str) != Some("Gentle")
        || doc.get("stale_after_minutes") != Some(&Value::from(1))
        || doc
            .get("attention")
            .is_some_and(|v| v.as_str() != Some("wait"))
        || doc.get("header").is_some_and(|v| !v.is_boolean())
        || doc.get("updated_at").is_some_and(|v| !v.is_string())
    {
        return Err("disallowed Gentle document field".into());
    }
    let lines = doc
        .get("lines")
        .and_then(Value::as_array)
        .ok_or("Gentle lines are required")?;
    if lines.len() > 128 {
        return Err("too many Gentle lines".into());
    }
    for line in lines {
        let line = line.as_object().ok_or("Gentle line must be an object")?;
        if line
            .get("text")
            .and_then(Value::as_str)
            .is_some_and(|text| text.chars().count() > 512 || text.len() > 2048)
        {
            return Err("Gentle text exceeds the native rendering bound".into());
        }
        if line
            .keys()
            .any(|k| !["key", "text", "style", "mark"].contains(&k.as_str()))
            || line.get("text").is_none_or(|v| !v.is_string())
            || line.get("key").is_some_and(|v| !v.is_string())
            || line.get("style").is_some_and(|v| {
                !matches!(
                    v.as_str(),
                    Some(
                        "title" | "section" | "normal" | "dim" | "accent" | "ok" | "warn" | "error"
                    )
                )
            })
            || line.get("mark").is_some_and(|v| {
                !matches!(
                    v.as_str(),
                    Some("done" | "current" | "pending" | "wait" | "block" | "info")
                )
            })
        {
            return Err("disallowed Gentle line field".into());
        }
    }
    panel_contract::parse_document(text).map_err(|_| "invalid native Gentle document")?;
    Ok(())
}
