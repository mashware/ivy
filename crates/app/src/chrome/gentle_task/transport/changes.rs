//! Producer-declared changed files and diffs, scoped to one live session.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Root {
    pub(crate) id: String,
    pub(crate) label: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ChangedFile {
    pub(crate) root: String,
    pub(crate) path: String,
    pub(crate) status: String,
    pub(crate) added: u64,
    pub(crate) deleted: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Changes {
    pub(crate) roots: Vec<Root>,
    pub(crate) files: Vec<ChangedFile>,
    pub(crate) truncated: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ChangeDiff {
    pub(crate) root: String,
    pub(crate) path: String,
    pub(crate) diff: String,
    pub(crate) truncated: bool,
}

use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const SCHEMA: &str = super::helpers::SCHEMA;
const TIMEOUT: Duration = Duration::from_secs(12);
pub(super) const INNER_MAX: usize = 2 * 1024 * 1024;
const DIFF_MAX: usize = 256 * 1024;

#[derive(Clone, Debug)]
pub(super) enum Read {
    Changes,
    Diff(String, String),
}

#[derive(Clone)]
pub(super) struct Pending {
    pub(super) read: Read,
    deadline: Instant,
}
pub(super) type Registry = Arc<Mutex<BTreeMap<String, Pending>>>;

#[derive(Default)]
pub(super) struct Monitor {
    next: u64,
    pub(super) pending: Registry,
    listed: BTreeSet<(String, String)>,
}

impl Monitor {
    pub(super) fn checked(
        &mut self,
        read: Read,
        supported: Option<(bool, bool)>,
        now: Instant,
    ) -> Result<Value, super::Event> {
        if !self
            .pending
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .is_empty()
        {
            return Err(failure(read, "A changes read is still pending."));
        }
        if let Read::Diff(root, path) = &read
            && !self.listed.contains(&(root.clone(), path.clone()))
        {
            return Err(failure(
                read,
                "This file is not in the latest changes list.",
            ));
        }
        let allowed = match (&read, supported) {
            (Read::Changes, Some((yes, _))) => yes,
            (Read::Diff(..), Some((_, yes))) => yes,
            _ => false,
        };
        if !allowed {
            return Err(failure(
                read,
                "Gentle does not currently support this changes request.",
            ));
        }
        Ok(self.request(read, now))
    }

    pub(super) fn observe(&mut self, value: &Value) -> Option<super::Event> {
        let native = value["type"] == "response" && value["command"] == "prompt";
        if native && value["success"] != false {
            return None;
        }
        let id = value[if native { "id" } else { "requestId" }].as_str()?;
        let read = self.take(id)?;
        let event = if native {
            failure(read, "Gentle rejected the changes request.")
        } else {
            result(read, value)
        };
        if let super::Event::Changes(Ok(snapshot)) = &event {
            self.listed = snapshot
                .files
                .iter()
                .map(|file| (file.root.clone(), file.path.clone()))
                .collect();
        }
        Some(event)
    }

    pub(super) fn request(&mut self, read: Read, now: Instant) -> Value {
        self.next += 1;
        let id = format!("ivy-changes-{}", self.next);
        let (method, params) = match &read {
            Read::Changes => ("get_changes", json!({})),
            Read::Diff(root, path) => ("get_change_diff", json!({"root":root,"path":path})),
        };
        self.pending
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(
                id.clone(),
                Pending {
                    read,
                    deadline: now + TIMEOUT,
                },
            );
        let inner = json!({"schema":SCHEMA,"requestId":id,"method":method,"params":params});
        json!({"type":"prompt","id":id,"message":format!("/gentle:desktop {inner}")})
    }
    pub(super) fn take(&self, id: &str) -> Option<Read> {
        self.pending
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(id)
            .map(|p| p.read)
    }
    pub(super) fn expired(&self, now: Instant) -> Vec<Read> {
        let mut pending = self.pending.lock().unwrap_or_else(|e| e.into_inner());
        let ids: Vec<_> = pending
            .iter()
            .filter(|(_, p)| p.deadline <= now)
            .map(|(id, _)| id.clone())
            .collect();
        ids.into_iter()
            .filter_map(|id| pending.remove(&id).map(|p| p.read))
            .collect()
    }
    pub(super) fn reset(&mut self) -> Vec<Read> {
        self.listed.clear();
        std::mem::take(&mut *self.pending.lock().unwrap_or_else(|e| e.into_inner()))
            .into_values()
            .map(|p| p.read)
            .collect()
    }
}

pub(super) fn failure(read: Read, reason: &str) -> super::Event {
    match read {
        Read::Changes => super::Event::Changes(Err(reason.into())),
        Read::Diff(..) => super::Event::ChangeDiff(Err(reason.into())),
    }
}

pub(super) fn result(read: Read, value: &Value) -> super::Event {
    if value["ok"] != true {
        return failure(read, "Gentle could not read the requested changes.");
    }
    let data = &value["data"];
    match read {
        Read::Changes => super::Event::Changes(
            parse_changes(data).ok_or_else(|| "Gentle sent invalid changes.".into()),
        ),
        Read::Diff(root, path) => {
            let parsed = (|| {
                if data["root"].as_str()? != root || data["path"].as_str()? != path {
                    return None;
                }
                let diff = data["diff"].as_str()?;
                if diff.len() > DIFF_MAX {
                    return None;
                }
                Some(ChangeDiff {
                    root,
                    path,
                    diff: diff.into(),
                    truncated: data["truncated"].as_bool()?,
                })
            })();
            super::Event::ChangeDiff(
                parsed.ok_or_else(|| "Gentle sent an invalid or oversized diff.".into()),
            )
        }
    }
}

fn parse_changes(data: &Value) -> Option<Changes> {
    let roots = data["roots"].as_array()?;
    let files = data["files"].as_array()?;
    if roots.len() > 200 || files.len() > 200 {
        return None;
    }
    let roots: Vec<Root> = roots
        .iter()
        .map(|r| {
            Some(Root {
                id: r["id"].as_str()?.into(),
                label: r["label"].as_str()?.into(),
            })
        })
        .collect::<Option<_>>()?;
    let files = files
        .iter()
        .map(|f| {
            let root = f["root"].as_str()?;
            if !roots.iter().any(|r| r.id == root) {
                return None;
            }
            Some(ChangedFile {
                root: root.into(),
                path: f["path"].as_str()?.into(),
                status: f["status"].as_str()?.into(),
                added: f["added"].as_u64()?,
                deleted: f["deleted"].as_u64()?,
            })
        })
        .collect::<Option<_>>()?;
    Some(Changes {
        roots,
        files,
        truncated: data["truncated"].as_bool()?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_require_advertised_exact_listed_targets_and_owner_reset_retires_them() {
        let mut monitor = Monitor::default();
        let now = Instant::now();
        assert!(monitor.checked(Read::Changes, None, now).is_err());
        assert!(
            monitor
                .checked(
                    Read::Diff("r1".into(), "a.txt".into()),
                    Some((true, true)),
                    now
                )
                .is_err()
        );
        let request = monitor
            .checked(Read::Changes, Some((true, true)), now)
            .unwrap();
        assert!(
            monitor
                .checked(Read::Changes, Some((true, true)), now)
                .is_err()
        );
        let response = json!({"ok":true,"requestId":request["id"],"data":{"roots":[{"id":"r1","label":"same"}],"files":[{"root":"r1","path":"a.txt","status":"modified","added":1,"deleted":0}],"truncated":false}});
        assert!(matches!(
            monitor.observe(&response),
            Some(super::super::Event::Changes(Ok(_)))
        ));
        assert!(
            monitor
                .checked(
                    Read::Diff("same".into(), "a.txt".into()),
                    Some((true, true)),
                    now
                )
                .is_err()
        );
        assert!(
            monitor
                .checked(
                    Read::Diff("r1".into(), "A.txt".into()),
                    Some((true, true)),
                    now
                )
                .is_err()
        );
        let request = monitor
            .checked(
                Read::Diff("r1".into(), "a.txt".into()),
                Some((true, true)),
                now,
            )
            .unwrap();
        let inner: Value = serde_json::from_str(
            request["message"]
                .as_str()
                .unwrap()
                .strip_prefix("/gentle:desktop ")
                .unwrap(),
        )
        .unwrap();
        assert_eq!(inner["params"], json!({"root":"r1","path":"a.txt"}));
        let old = request["id"].clone();
        assert_eq!(monitor.reset().len(), 1);
        assert!(monitor.observe(&json!({"ok":true,"requestId":old,"data":{"root":"r1","path":"a.txt","diff":"wrong owner","truncated":false}})).is_none());
        assert!(
            monitor
                .checked(
                    Read::Diff("r1".into(), "a.txt".into()),
                    Some((true, true)),
                    now
                )
                .is_err()
        );
    }
}
