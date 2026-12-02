//! Explicit-launch preparation and receiving-side Gentle ownership.
use super::*;
use panel_control::gentle::{Outcome, Reason, lease::Permit};

pub(crate) fn set_gentle_lifetime(control: &PaneControl, scope: term_core::ForegroundScope) {
    control
        ._channel
        .gentle_lease()
        .set_lifetime(Arc::new(move || scope.is_open()));
}

pub(crate) fn arm_gentle_pane(pane: &mut crate::Pane) {
    let Some(control) = pane.control.as_mut() else {
        return;
    };
    let Ok(scope) = pane.pty.foreground_scope() else {
        return;
    };
    arm_gentle_services(
        control,
        &pane.panel_state,
        Some(pane.restoration.route.callback()),
        pane.pty
            .foreground_scope()
            .ok()
            .map(crate::panel::overlay::Authority::new),
        pane.pty
            .foreground_scope()
            .map(crate::panel::provenance_route::inspector)
            .unwrap_or_else(|_| crate::panel::provenance_route::unavailable()),
    );
    set_gentle_lifetime(control, scope);
}

pub(crate) fn fail_gentle_launch(control: &PaneControl) {
    control._channel.gentle_lease().revoke(Reason::Failed);
}

pub(crate) fn arm_gentle_services(
    control: &mut PaneControl,
    state: &PanelState,
    sessions: Option<panel_control::session::SessionHandler>,
    authority: Option<Arc<crate::panel::overlay::Authority>>,
    inspector: crate::panel::provenance_route::Inspector,
) {
    #[cfg(unix)]
    {
        let publisher = authority.as_ref().map(|authority| {
            crate::panel::overlay::service(
                state,
                Arc::clone(authority),
                control.sender_for_gentle.clone(),
                Arc::clone(&control.wake),
            )
        });
        control
            ._channel
            .install_authorization_services(sessions, publisher, Some(inspector));
        control.authority = authority;
    }
    #[cfg(windows)]
    {
        control._channel.install_publication_scope(inspector);
        let _ = (state, sessions, authority);
    }
}

pub(crate) fn begin_gentle_launch(control: &PaneControl, enabled: bool) -> Result<String, String> {
    if !enabled {
        return Err("Gentle integration is disabled".into());
    }
    control._channel.gentle_lease().begin_launch()
}
pub(super) fn apply_gentle(
    control: &mut PaneControl,
    state: &mut PanelState,
    connection: panel_control::Connection,
    permit: Permit,
    panel: Option<panel_contract::Panel>,
    now: SystemTime,
) -> Answer {
    let outcome = permit.outcome();
    let result = permit.commit(|| match outcome {
        Outcome::Snapshot => crate::panel::gentle::gentle_deliver(
            state,
            connection,
            permit.generation(),
            panel.ok_or("Gentle snapshot requires document")?,
            now,
        ),
        Outcome::Detach => {
            crate::panel::gentle::gentle_lifecycle(
                state,
                connection,
                permit.generation(),
                outcome,
                now,
            );
            Ok(())
        }
        _ => {
            if !crate::panel::gentle::gentle_lifecycle(
                state,
                connection,
                permit.generation(),
                outcome,
                now,
            ) {
                crate::panel::gentle::gentle_deliver(
                    state,
                    connection,
                    permit.generation(),
                    crate::panel::gentle::gentle_unavailable(outcome),
                    now,
                )?;
                state.release(connection);
            }
            Ok(())
        }
    });
    match result {
        Ok(()) => {
            control.did.applied += 1;
            Answer::Taken
        }
        Err(why) => {
            control.did.refused += 1;
            Answer::Refused(why)
        }
    }
}
pub(super) fn gentle_closed(
    _control: &mut PaneControl,
    state: &mut PanelState,
    connection: panel_control::Connection,
    now: SystemTime,
) {
    if let Some((owner, generation)) = crate::panel::gentle::gentle_owned(state)
        && owner == connection
    {
        crate::panel::gentle::gentle_lifecycle(
            state,
            connection,
            &generation,
            Outcome::Unavailable,
            now,
        );
    }
}
pub(crate) fn disable_gentle(control: &mut PaneControl, state: &mut PanelState) {
    control._channel.gentle_lease().revoke(Reason::Disabled);
    if let Some((connection, generation)) = crate::panel::gentle::gentle_owned(state) {
        crate::panel::gentle::gentle_lifecycle(
            state,
            connection,
            &generation,
            Outcome::Detach,
            SystemTime::now(),
        );
    }
}

/// The prepared endpoint exists before spawning the ordinary TUI. Keep this bundle until pane
/// assembly; recreating its channel would lose the already-consumed grant and queued update.
pub(crate) struct PreparedLaunch {
    pub(crate) state: PanelState,
    pub(crate) control: PaneControl,
    pub(crate) token: String,
}
impl PreparedLaunch {
    pub(crate) fn new(
        ctx: &egui::Context,
        dir: &PanelDir,
        reads: ReadActivity,
        enabled: bool,
    ) -> Result<Self, String> {
        if !enabled {
            return Err("Gentle integration is disabled".into());
        }
        let state = PanelState::default();
        let wake = ctx.clone();
        let control = channel::open_with_authority(
            dir,
            &state,
            reads,
            None,
            None,
            crate::panel::provenance_route::unavailable(),
            move || wake.request_repaint(),
            channel::control_hwnd(ctx),
        )
        .ok_or("Gentle pane endpoint is unavailable")?;
        let token = begin_gentle_launch(&control, true)?;
        Ok(Self {
            state,
            control,
            token,
        })
    }
}

pub(crate) fn configure(window: &mut Window, enabled: bool) {
    if !enabled {
        for pane in window.all_panes_mut() {
            if let Some(control) = &mut pane.control {
                disable_gentle(control, &mut pane.panel_state);
            }
        }
    }
    window.gentle_enabled = enabled;
}

#[cfg(test)]
#[cfg(unix)]
mod tests {
    // Unix socket binding supplies the real inbox; Windows uses its native HWND channel fixture.
    use super::*;
    fn panel(text: &str) -> panel_contract::Panel {
        panel_contract::parse_document(&serde_json::json!({"lines":[text]}).to_string()).unwrap()
    }
    #[test]
    fn queued_update_cannot_replace_foreign_document_after_disable() {
        let dir = PanelDir::create().unwrap();
        let mut state = PanelState::default();
        let mut control =
            PaneControl::open(&dir, state.reader(), ReadActivity::default(), || {}).unwrap();
        let token = begin_gentle_launch(&control, true).unwrap();
        let lease = control._channel.gentle_lease();
        let attached = lease.attach(3, &token, "owner").unwrap();
        let permit = lease
            .admit(3, &attached.generation, 1, Outcome::Snapshot)
            .unwrap();
        let (answer, response) = sync_channel(1);
        control.enqueue_for_tests(Delivery {
            connection: 3,
            what: What::GentleUpdate {
                permit,
                panel: Some(panel("late Gentle")),
            },
            origin: panel_control::PublicationOrigin::Inside,
            answer,
        });
        state
            .deliver(9, "foreign", panel("foreign"), SystemTime::now())
            .unwrap();
        disable_gentle(&mut control, &mut state);
        control.apply(&mut state, &mut Default::default(), SystemTime::now());
        assert!(matches!(response.recv().unwrap(), Answer::Refused(_)));
        assert!(state.reader().read().unwrap().unwrap().contains("foreign"));
        assert_eq!(state.held_by(), Some("foreign"));
    }
    #[test]
    fn status_refusal_never_takes_foreign_holder_and_disable_clears_only_committed_own_state() {
        let dir = PanelDir::create().unwrap();
        let mut state = PanelState::default();
        let mut control =
            PaneControl::open(&dir, state.reader(), ReadActivity::default(), || {}).unwrap();
        state
            .deliver(9, "foreign", panel("foreign"), SystemTime::now())
            .unwrap();
        let token = begin_gentle_launch(&control, true).unwrap();
        let lease = control._channel.gentle_lease();
        let attached = lease.attach(3, &token, "owner").unwrap();
        let permit = lease
            .admit(3, &attached.generation, 1, Outcome::MissingService)
            .unwrap();
        assert!(matches!(
            apply_gentle(&mut control, &mut state, 3, permit, None, SystemTime::now()),
            Answer::Refused(_)
        ));
        assert!(state.document().unwrap().contains("foreign"));
        state.release(9);
        let permit = lease
            .admit(3, &attached.generation, 2, Outcome::Snapshot)
            .unwrap();
        assert!(matches!(
            apply_gentle(
                &mut control,
                &mut state,
                3,
                permit,
                Some(panel("own")),
                SystemTime::now()
            ),
            Answer::Taken
        ));
        disable_gentle(&mut control, &mut state);
        assert!(state.reader().read().unwrap().is_err());
        assert!(state.held_by().is_none());
    }
}

#[cfg(test)]
#[cfg(unix)]
mod invalid_document_tests {
    // Real Unix endpoint bypasses producer-side validation to exercise the receiving boundary.
    use super::*;
    use std::io::{Read, Write};
    fn exchange(stream: &mut (impl Read + Write), value: serde_json::Value) -> serde_json::Value {
        let mut line = serde_json::to_vec(&value).unwrap();
        line.push(b'\n');
        stream.write_all(&line).unwrap();
        let mut bytes = Vec::new();
        let mut byte = [0];
        loop {
            assert_eq!(stream.read(&mut byte).unwrap(), 1);
            if byte[0] == b'\n' {
                break;
            }
            bytes.push(byte[0]);
        }
        serde_json::from_slice(&bytes).unwrap()
    }
    #[test]
    fn native_oversized_visible_text_never_reaches_document_commit() {
        let dir = PanelDir::create().unwrap();
        let mut state = PanelState::default();
        state
            .deliver(
                9,
                "foreign",
                panel_contract::parse_document(r#"{"lines":["foreign"]}"#).unwrap(),
                SystemTime::now(),
            )
            .unwrap();
        state.release(9);
        let mut control =
            PaneControl::open(&dir, state.reader(), ReadActivity::default(), || {}).unwrap();
        let token = begin_gentle_launch(&control, true).unwrap();
        let (sent, received) = sync_channel(1);
        let path = dir.path().to_owned();
        let id = dir.id().to_owned();
        let client = std::thread::spawn(move || {
            let mut stream = panel_control::endpoint::connect(&path, &id).unwrap();
            let attached = exchange(
                &mut stream,
                serde_json::json!({"tool":"gentle_attach","v":1,"token":token,"session":"owner"}),
            );
            let refused = exchange(
                &mut stream,
                serde_json::json!({"tool":"gentle_update","v":1,"generation":attached["generation"],"sequence":1,"outcome":"snapshot","document":{"v":1,"phase":"Gentle","stale_after_minutes":1,"lines":[{"text":"a".repeat(513)}]}}),
            );
            sent.send(refused).unwrap();
        });
        let until = std::time::Instant::now() + std::time::Duration::from_secs(3);
        let refused = loop {
            control.apply(&mut state, &mut Default::default(), SystemTime::now());
            match received.recv_timeout(std::time::Duration::from_millis(1)) {
                Ok(reply) => break reply,
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                    assert!(std::time::Instant::now() < until)
                }
                Err(error) => panic!("native client ended without reply: {error}"),
            }
        };
        assert_eq!(refused["terminal"], true);
        client.join().unwrap();
        control.apply(&mut state, &mut Default::default(), SystemTime::now());
        assert!(state.held_by().is_none());
        assert!(state.reader().read().unwrap().unwrap().contains("foreign"));
    }
}

#[cfg(all(test, windows))]
mod tests {
    crate::windows_unix_omission!(
        queued_update_cannot_replace_foreign_document_after_disable,
        "unix-only: uses a Unix socket Channel fixture; Windows requires its native HWND services"
    );
    crate::windows_unix_omission!(
        status_refusal_never_takes_foreign_holder_and_disable_clears_only_committed_own_state,
        "unix-only: uses a Unix socket Channel fixture; Windows requires its native HWND services"
    );
}

#[cfg(all(test, windows))]
mod invalid_document_tests {
    crate::windows_unix_omission!(
        native_oversized_visible_text_never_reaches_document_commit,
        "unix-only: sends raw requests through a Unix socket Channel fixture"
    );
}
