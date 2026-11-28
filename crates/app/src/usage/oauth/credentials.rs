//! Credential selection and an opaque read-boundary owner witness (D135).

use super::{Agent, Problem, Secret, Value, valid};
use sha2::{Digest, Sha256};
use std::{
    ffi::OsString,
    io::Read,
    path::{Path, PathBuf},
};

const MAX_FILE: u64 = 1 << 20;

/// One-way binding to the chosen file, bearer credential and known identity metadata.
#[derive(Clone, PartialEq, Eq)]
pub(in crate::usage) struct Owner([u8; 32]);

impl std::fmt::Debug for Owner {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Owner(redacted)")
    }
}

impl Owner {
    fn of(parts: &[&[u8]]) -> Self {
        let mut hash = Sha256::new();
        for part in parts {
            hash.update((part.len() as u64).to_le_bytes());
            hash.update(part);
        }
        Self(hash.finalize().into())
    }

    #[cfg(test)]
    pub(in crate::usage) fn fixture(label: &str) -> Self {
        Self::of(&[b"fixture", label.as_bytes()])
    }
}

#[derive(Debug)]
pub(super) struct SignIn {
    pub(super) token: Secret,
    pub(super) account: Option<String>,
    user: Option<String>,
    expires_at: Option<i64>,
    pub(super) owner: Owner,
}

impl SignIn {
    pub(super) fn expired(&self, now: i64) -> bool {
        self.expires_at.is_some_and(|at| at <= now)
    }

    pub(super) fn accepts_identity(&self, root: &Value) -> bool {
        [
            ("account_id", self.account.as_deref()),
            ("user_id", self.user.as_deref()),
        ]
        .into_iter()
        .all(|(key, expected)| match (expected, root.get(key)) {
            (Some(expected), Some(supplied)) if !supplied.is_null() => {
                supplied.as_str() == Some(expected)
            }
            _ => true,
        })
    }
}

/// Resolves path metadata only; never reads a credential file.
pub(in crate::usage) fn configured_path(agent: Agent) -> Result<Option<PathBuf>, Problem> {
    sign_in_path(
        agent,
        |name| std::env::var_os(name),
        std::env::home_dir().as_deref(),
    )
}

pub(in crate::usage) fn sign_in_path(
    agent: Agent,
    var: impl Fn(&str) -> Option<OsString>,
    home: Option<&Path>,
) -> Result<Option<PathBuf>, Problem> {
    let (variable, folder, file) = match agent {
        Agent::Codex => ("CODEX_HOME", ".codex", "auth.json"),
        Agent::Claude => ("CLAUDE_CONFIG_DIR", ".claude", ".credentials.json"),
    };
    let root = match var(variable) {
        // D135 chooses an explicit error for unsupported relative profiles; selecting home here
        // would silently ask for another account's allowance.
        Some(value) => {
            let path = PathBuf::from(value);
            if !path.is_absolute() {
                return Err(Problem::Profile);
            }
            path
        }
        None => match home {
            Some(home) => home.join(folder),
            None => return Ok(None),
        },
    };
    Ok(Some(root.join(file)))
}

/// Loads credentials without applying expiry, so a refused/expired read still carries its owner.
pub(super) fn load(agent: Agent, path: &Path) -> Result<Option<SignIn>, Problem> {
    let file = match std::fs::File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err(Problem::Unreadable),
    };
    let mut bytes = Vec::new();
    file.take(MAX_FILE + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| Problem::Unreadable)?;
    // Untyped decoder errors are discarded: typed errors can quote rejected credential values.
    let root: Value = serde_json::from_slice(&bytes).map_err(|_| Problem::Unreadable)?;
    let (token, account, user, expires_at) = match agent {
        Agent::Codex => {
            let tokens = &root["tokens"];
            let Some(token) =
                text(&tokens["access_token"]).or_else(|| text(&tokens["accessToken"]))
            else {
                return Ok(None);
            };
            let access = jwt_claims(&token).unwrap_or(Value::Null);
            let id = text(&tokens["id_token"])
                .or_else(|| text(&tokens["idToken"]))
                .and_then(|token| jwt_claims(&token))
                .unwrap_or(Value::Null);
            let claim = |key: &str| {
                text(&id["https://api.openai.com/auth"][key])
                    .or_else(|| text(&access["https://api.openai.com/auth"][key]))
            };
            let account = text(&tokens["account_id"])
                .or_else(|| text(&tokens["accountId"]))
                .or_else(|| claim("chatgpt_account_id"));
            let user = claim("chatgpt_user_id").or_else(|| claim("user_id"));
            let expires = access["exp"].as_i64();
            (token, account, user, expires)
        }
        Agent::Claude => {
            let oauth = &root["claudeAiOauth"];
            let Some(token) = text(&oauth["accessToken"]) else {
                return Ok(None);
            };
            (
                token,
                None,
                None,
                oauth["expiresAt"].as_i64().map(|millis| millis / 1000),
            )
        }
    };
    let account = account.filter(|account| valid(account));
    let user = user.filter(|user| valid(user));
    let provider: &[u8] = match agent {
        Agent::Codex => b"codex",
        Agent::Claude => b"claude",
    };
    let owner = Owner::of(&[
        provider,
        path.as_os_str().as_encoded_bytes(),
        token.as_bytes(),
        account.as_deref().unwrap_or_default().as_bytes(),
        user.as_deref().unwrap_or_default().as_bytes(),
    ]);
    Ok(Some(SignIn {
        token: Secret(token),
        account,
        user,
        expires_at,
        owner,
    }))
}

#[cfg(test)]
pub(super) fn read_sign_in(agent: Agent, path: &Path, now: i64) -> Result<Option<SignIn>, Problem> {
    let found = load(agent, path)?;
    if found.as_ref().is_some_and(|sign_in| sign_in.expired(now)) {
        return Err(Problem::SignIn);
    }
    Ok(found)
}

fn text(value: &Value) -> Option<String> {
    value
        .as_str()
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(str::to_owned)
}

/// Unverified claims only constrain local expiry and reject a contradictory response identity.
fn jwt_claims(token: &str) -> Option<Value> {
    use base64::Engine;
    let payload = token.split('.').nth(1)?;
    let bytes = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(payload.trim_end_matches('='))
        .ok()?;
    serde_json::from_slice(&bytes).ok()
}
