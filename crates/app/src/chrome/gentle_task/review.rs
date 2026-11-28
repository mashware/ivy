//! Native review reads and feedback keep the exact task owner (D133).
use super::*;
use crate::viewer::native::{Action, Change};

pub(super) fn changes(task: &mut Task, result: Result<transport::changes::Changes, String>) {
    let Some(review) = &mut task.review else {
        return;
    };
    match result {
        Ok(snapshot) => {
            let rows = snapshot
                .files
                .into_iter()
                .map(|file| Change {
                    label: snapshot
                        .roots
                        .iter()
                        .find(|root| root.id == file.root)
                        .map_or_else(|| file.root.clone(), |root| root.label.clone()),
                    root: file.root,
                    path: file.path,
                    added: file.added,
                    deleted: file.deleted,
                })
                .collect();
            review.set_changes(rows, snapshot.truncated);
        }
        Err(reason) => review.fail(reason),
    }
}

pub(super) fn diff(task: &mut Task, result: Result<transport::changes::ChangeDiff, String>) {
    let Some(review) = &mut task.review else {
        return;
    };
    match result {
        Ok(diff) => review.install_diff(diff.root, diff.path, diff.diff, diff.truncated),
        Err(reason) => review.fail(reason),
    }
}

pub(super) fn failed(task: &mut Task, reason: &str, uncertain: bool) {
    if let Some(review) = &mut task.review {
        if review.is_pending() {
            review.rejected(format!("{reason} Feedback is retained."), uncertain);
        } else if uncertain {
            review.fail(format!(
                "{reason} The original session is unavailable; feedback is retained."
            ));
        }
    }
}

pub(super) fn dispatch(task: &mut Task, action: Action) {
    let Some(session) = task.session.as_mut() else {
        if let Some(review) = &mut task.review {
            review.fail("The original session is unavailable; feedback is retained.".into());
        }
        return;
    };
    if matches!(action, Action::Refresh | Action::Diff { .. })
        && !task
            .review
            .as_mut()
            .is_some_and(|review| review.begin_read())
    {
        return;
    }
    let result = match action {
        Action::Refresh => session.request_changes(),
        Action::Diff { root, path } => session.request_diff(&root, &path),
        Action::Send(text) => {
            let review = task.review.as_mut().expect("visible native review");
            if task.turn != Turn::Ready || review.is_pending() || review.is_uncertain() {
                review.fail("The owning session is not ready; feedback is retained.".into());
                return;
            }
            match session.follow_up(&text) {
                Ok(()) => {
                    review.begin_submission(&text);
                    task.awaiting_prompt_receipt = true;
                    task.turn = Turn::Working;
                    task.issue = None;
                    Ok(())
                }
                Err(error) => Err(error),
            }
        }
    };
    if let Err(reason) = result
        && let Some(review) = &mut task.review
    {
        review.fail(reason);
    }
}

pub(super) fn discard(state: &mut GentleTasks, id: u64) {
    if let Some(task) = state.sessions.get_mut(&id) {
        if task.session.is_some() {
            return;
        }
        if task
            .review
            .as_ref()
            .is_some_and(|review| review.has_unsent())
        {
            task.review.as_mut().unwrap().fail(
                "Send or explicitly clear review feedback before discarding this conversation."
                    .into(),
            );
            state.selected_conversation = Some(id);
            task.review.as_mut().unwrap().open = true;
            return;
        }
    }
    state.sessions.remove(&id);
    if state.selected_conversation == Some(id) {
        state.selected_conversation = None;
    }
}
