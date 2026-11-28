//! Native sessions are destinations, never synthetic console panes (D133).
use super::{Destination, model};
use crate::{Window, chrome::gentle_task, project::Key};
use eframe::egui;

pub(super) fn enrich(window: &Window, sections: &mut Vec<model::Section>) {
    for entry in &window.board.native_entries {
        let identity = entry
            .project
            .as_ref()
            .filter(|project| matches!(project.key, Key::Repository(_)));
        let key = identity.as_ref().map(|project| project.key.clone());
        if !sections.iter().any(|section| section.key == key) {
            sections.push(model::Section {
                key,
                kind: identity.map_or(model::Kind::Other, |project| model::Kind::Repository {
                    name: project.name.clone(),
                }),
                entries: Vec::new(),
                roadmap: None,
                ink: None,
            });
        }
    }
}

fn matches(entry: &gentle_task::BoardEntry, key: &Option<Key>) -> bool {
    let project = entry
        .project
        .as_ref()
        .filter(|project| matches!(project.key, Key::Repository(_)));
    project.map(|project| &project.key) == key.as_ref()
}

pub(super) fn has(window: &Window, key: &Option<Key>) -> bool {
    window
        .board
        .native_entries
        .iter()
        .any(|entry| matches(entry, key) && visible(entry, &window.board.filter))
}

fn visible(entry: &gentle_task::BoardEntry, filter: &super::filter::Filter) -> bool {
    if filter.claiming_only && entry.questions.is_empty() {
        return false;
    }
    let text = format!(
        "Gentle session {:?} {} {}",
        entry.destination,
        entry.directory.display(),
        entry.questions.join("\n")
    );
    filter.query.is_empty() || text.to_lowercase().contains(&filter.query.to_lowercase())
}

pub(super) fn paint(window: &mut Window, ui: &mut egui::Ui, key: &Option<Key>) {
    for entry in window
        .board
        .native_entries
        .iter()
        .filter(|entry| matches(entry, key))
    {
        let Destination::Gentle(id) = entry.destination else {
            continue;
        };
        if window.board.filter.claiming_only && entry.questions.is_empty() {
            continue;
        }
        let text = format!(
            "Gentle session #{id} · {}\n{}",
            entry.directory.display(),
            entry.questions.join("\n")
        );
        if !window.board.filter.query.is_empty()
            && !text
                .to_lowercase()
                .contains(&window.board.filter.query.to_lowercase())
        {
            continue;
        }
        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.strong(if !entry.connected {
                "Disconnected · retained conversation"
            } else if entry.questions.is_empty() {
                "Gentle conversation"
            } else {
                "Waiting for you"
            });
            for question in &entry.questions {
                ui.label(question);
            }
            if ui
                .button(format!("Open Gentle session #{id}"))
                .on_hover_text(entry.directory.display().to_string())
                .clicked()
            {
                window.board.native_activate = Some(entry.destination);
            }
        });
    }
}
