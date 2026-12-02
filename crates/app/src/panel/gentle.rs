//! Cleanup requires both the holder and the exact document generation, never a source label.
use super::PanelState;
use panel_control::{Connection, gentle::Outcome};
use std::time::SystemTime;

pub(crate) fn gentle_deliver(
    state: &mut PanelState,
    connection: Connection,
    generation: &str,
    panel: panel_contract::Panel,
    now: SystemTime,
) -> Result<(), String> {
    state.deliver(connection, "Gentle", panel, now)?;
    state.gentle_document = Some((connection, generation.into()));
    Ok(())
}
pub(crate) fn gentle_lifecycle(
    state: &mut PanelState,
    connection: Connection,
    generation: &str,
    outcome: Outcome,
    now: SystemTime,
) -> bool {
    if state
        .gentle_document
        .as_ref()
        .is_none_or(|(c, g)| *c != connection || g != generation)
        || (state.holder.as_ref().map(|h| h.connection) != Some(connection)
            && !(outcome == Outcome::Detach
                && state.holder.as_ref().map(|h| h.connection).is_none()))
    {
        return false;
    }
    if outcome == Outcome::Detach {
        super::document::clear(state);
        state.channel_publication = None;
        state.gentle_document = None;
        state.release(connection);
        return true;
    }
    let mut panel = state
        .last_good
        .as_deref()
        .cloned()
        .expect("owned Gentle document exists");
    let text = lifecycle_text(outcome);
    let notice = panel_contract::parse_document(
        &serde_json::json!({"lines":[{"text":text,"style":"dim"}]}).to_string(),
    )
    .expect("fixed lifecycle panel");
    panel.attention = None;
    panel.lines.extend(notice.lines);
    // The last reading remains evidence; an ended observation is not a new successful read.
    state.commit(panel);
    state.gentle_document = Some((connection, generation.into()));
    state.layout = None;
    state.release(connection);
    let _ = now;
    true
}
pub(crate) fn gentle_owned(state: &PanelState) -> Option<(Connection, String)> {
    state.gentle_document.clone()
}
pub(crate) fn gentle_unavailable(outcome: Outcome) -> panel_contract::Panel {
    panel_contract::parse_document(&serde_json::json!({"v":1,"phase":"Gentle","stale_after_minutes":1,"lines":[{"key":"gentle-observation","text":lifecycle_text(outcome),"style":"dim"}]}).to_string()).expect("fixed Gentle lifecycle panel")
}

fn lifecycle_text(outcome: Outcome) -> &'static str {
    match outcome {
        Outcome::MissingService => "Gentle observation unavailable: session service is missing.",
        Outcome::UnsupportedService => {
            "Gentle observation unavailable: session service is unsupported."
        }
        Outcome::Ended => "Gentle observation ended. This does not declare the task finished.",
        _ => "Gentle observation unavailable: the connection ended.",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn panel(text: &str) -> panel_contract::Panel {
        panel_contract::parse_document(&serde_json::json!({"lines":[text]}).to_string()).unwrap()
    }
    #[test]
    fn cleanup_requires_committed_generation_and_holder() {
        let mut state = PanelState::default();
        let now = SystemTime::now();
        gentle_deliver(&mut state, 1, "old", panel("old"), now).unwrap();
        gentle_deliver(&mut state, 1, "new", panel("new"), now).unwrap();
        assert!(!gentle_lifecycle(
            &mut state,
            1,
            "old",
            Outcome::Detach,
            now
        ));
        assert!(state.document().unwrap().contains("new"));
        state.release(1);
        state.deliver(2, "foreign", panel("foreign"), now).unwrap();
        assert!(!gentle_lifecycle(
            &mut state,
            1,
            "new",
            Outcome::Detach,
            now
        ));
        assert!(state.document().unwrap().contains("foreign"));
    }
    #[test]
    fn unavailable_retains_reading_without_completion_and_detach_clears_readback() {
        let mut state = PanelState::default();
        let now = SystemTime::now();
        gentle_deliver(&mut state, 1, "one", panel("reading"), now).unwrap();
        assert!(gentle_lifecycle(
            &mut state,
            1,
            "one",
            Outcome::Unavailable,
            now
        ));
        let document = state.reader().read().unwrap().unwrap();
        assert!(document.contains("reading") && document.contains("observation unavailable"));
        assert!(state.held_by().is_none());
        assert!(gentle_lifecycle(&mut state, 1, "one", Outcome::Detach, now));
        assert!(state.reader().read().unwrap().is_err());
        gentle_deliver(&mut state, 2, "two", panel("next"), now).unwrap();
        assert!(gentle_lifecycle(&mut state, 2, "two", Outcome::Detach, now));
        assert!(state.reader().read().unwrap().is_err());
    }
}
