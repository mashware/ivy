//! Saved source authority is separate from chip presentation and local-history collection.
use super::View;
use crate::{
    Window,
    settings::{Usage, document::Document, store::Store},
};
use std::path::PathBuf;

#[derive(Clone, Copy)]
enum Grant {
    SignIn,
    Client,
}
impl Grant {
    fn index(self) -> usize {
        match self {
            Self::SignIn => 0,
            Self::Client => 1,
        }
    }
    fn key(self) -> &'static str {
        match self {
            Self::SignIn => "usage.codex.sign_in",
            Self::Client => "usage.codex.client",
        }
    }
}
#[derive(Default)]
pub(super) struct State {
    revoked: [bool; 2],
    versions: [u64; 2],
    pub(super) error: Option<String>,
    #[cfg(test)]
    path: Option<PathBuf>,
}
#[cfg(test)]
pub(super) fn save_path_for_test(view: &mut View, path: PathBuf) {
    view.consent.path = Some(path);
}

pub(crate) fn versions(view: &View) -> [u64; 2] {
    view.consent.versions
}

pub(crate) fn configure(view: &mut View, preferences: Usage) {
    view.preferences = preferences;
    if view.measuring {
        return;
    }
    view.oauth
        .codex
        .set_enabled(preferences.codex_sign_in && !view.consent.revoked[0]);
    view.allowances
        .set_enabled(preferences.codex_client && !view.consent.revoked[1]);
}

pub(crate) fn apply_intent(
    view: &mut View,
    intent: crate::settings::editor::UsageEnableIntent,
    at: [u64; 2],
) {
    if view.measuring {
        return;
    }
    for (grant, requested, enabled) in [
        (
            Grant::SignIn,
            intent.sign_in,
            view.preferences.codex_sign_in,
        ),
        (Grant::Client, intent.client, view.preferences.codex_client),
    ] {
        let index = grant.index();
        // An enable queued before a later disable cannot undo that revocation (D137).
        if requested && enabled && at[index] == view.consent.versions[index] {
            view.consent.revoked[index] = false;
            set_enabled(view, grant, true);
        }
    }
}
fn set_enabled(view: &mut View, grant: Grant, enabled: bool) {
    match grant {
        Grant::SignIn => view.oauth.codex.set_enabled(enabled),
        Grant::Client => view.allowances.set_enabled(enabled),
    }
}
fn persist(path: PathBuf, grant: Grant, enabled: bool) -> Result<(), String> {
    let (mut store, text) = Store::open(path)?;
    let mut draft = Document::new(text);
    let field = draft
        .fields
        .iter_mut()
        .find(|field| field.key == grant.key())
        .expect("source grant field");
    field.value = if enabled { "on" } else { "off" }.into();
    store.save(&draft.text())
}
fn change(window: &mut Window, grant: Grant, enabled: bool) {
    let index = grant.index();
    if !enabled {
        let view = &mut window.usage;
        view.consent.revoked[index] = true;
        view.consent.versions[index] = view.consent.versions[index].wrapping_add(1);
        set_enabled(view, grant, false);
    }
    let result = (|| {
        if window.usage.measuring {
            return Err("Measurement: configuration I/O is disabled.".into());
        }
        if window.settings_editor.is_open() || window.settings_editor.is_applying() {
            return Err("Close Settings and wait for pending settings to apply first.".into());
        }
        #[cfg(not(test))]
        let path = crate::settings::path();
        #[cfg(test)]
        let path = window.usage.consent.path.clone();
        persist(
            path.ok_or("The configuration directory is unavailable.")?,
            grant,
            enabled,
        )
    })();
    let view = &mut window.usage;
    match result {
        Ok(()) => {
            match grant {
                Grant::SignIn => view.preferences.codex_sign_in = enabled,
                Grant::Client => view.preferences.codex_client = enabled,
            }
            if enabled {
                view.consent.revoked[index] = false;
            }
            set_enabled(view, grant, enabled);
            view.consent.error = None;
        }
        Err(why) => {
            view.consent.error = Some(if enabled {
                format!("Allowance reads were not enabled: {why}")
            } else {
                format!(
                    "Reads stopped in this window. The saved permission could not be changed and may resume after restart: {why}"
                )
            })
        }
    }
}
pub(super) fn requested(window: &mut Window) {
    let sign_in = window.usage.oauth.codex.take_request();
    let client = window.usage.allowances.take_request();
    for (grant, enabled) in [(Grant::SignIn, sign_in), (Grant::Client, client)] {
        if let Some(enabled) = enabled {
            change(window, grant, enabled);
        }
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
pub(crate) fn source_fixture(view: &mut View) -> std::sync::Arc<std::sync::atomic::AtomicUsize> {
    tests::stub(view)
}
#[cfg(test)]
pub(crate) fn source_admission(view: &mut View, ctx: &eframe::egui::Context) -> bool {
    view.oauth
        .begin_pass_shown(ctx, std::time::Instant::now(), [true, true]);
    view.oauth.codex.wait_for_reply();
    view.allowances.tick(ctx, std::time::Instant::now(), true);
    view.allowances.polling()
}
#[cfg(test)]
pub(crate) fn revoke_sign_in(window: &mut Window) {
    change(window, Grant::SignIn, false);
}
