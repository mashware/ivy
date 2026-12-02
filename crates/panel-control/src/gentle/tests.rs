use super::*;
use lease::Lease;
use serde_json::json;

fn document() -> Value {
    json!({"v":1,"phase":"Gentle","stale_after_minutes":1,"lines":[{"key":"title","text":"Gentle","style":"title"}]})
}
fn request(document: Value) -> Vec<u8> {
    serde_json::to_vec(&json!({"tool":"gentle_update","v":1,"generation":"a".repeat(64),"sequence":1,"outcome":"snapshot","document":document})).unwrap()
}
#[test]
fn strict_parser_refuses_extra_fields_and_unsafe_native_content() {
    assert!(Request::parse(&request(document())).is_ok());
    let mut long = document();
    long["lines"][0]["text"] = json!("a".repeat(513));
    assert!(Request::parse(&request(long)).is_err());
    for (field, value) in [
        ("actions", json!([])),
        ("consumption", json!({})),
        ("attention", json!("done")),
    ] {
        let mut doc = document();
        doc[field] = value;
        assert!(Request::parse(&request(doc)).is_err(), "{field}");
    }
    let mut doc = document();
    doc["lines"][0]["command"] = json!("secret");
    assert!(Request::parse(&request(doc)).is_err());
    let mut envelope: Value = serde_json::from_slice(&request(document())).unwrap();
    envelope["source"] = json!("Gentle");
    assert!(Request::parse(&serde_json::to_vec(&envelope).unwrap()).is_err());
    envelope.as_object_mut().unwrap().remove("source");
    envelope["sequence"] = json!(MAX_SEQUENCE + 1);
    assert!(Request::parse(&serde_json::to_vec(&envelope).unwrap()).is_err());
}
#[test]
fn parser_enforces_literal_bytes_and_lifecycle_shape() {
    let mut doc = document();
    doc["lines"][0]["text"] = json!("é".repeat(1100));
    assert!(Request::parse(&request(doc)).is_err());
    let mut envelope: Value = serde_json::from_slice(&request(document())).unwrap();
    envelope["outcome"] = json!("detach");
    envelope["document"] = Value::Null;
    assert!(Request::parse(&serde_json::to_vec(&envelope).unwrap()).is_err());
    envelope.as_object_mut().unwrap().remove("document");
    assert!(Request::parse(&serde_json::to_vec(&envelope).unwrap()).is_ok());
    assert!(Request::parse(&vec![b' '; MAX_REQUEST + 1]).is_err());
}
#[test]
fn disable_between_admission_and_commit_prevents_the_document_effect() {
    let lease = Lease::default();
    let token = lease.begin_launch().unwrap();
    let attached = lease.attach(3, &token, "session").unwrap();
    let pending = lease
        .admit(3, &attached.generation, 1, Outcome::Snapshot)
        .unwrap();
    let watch = lease.watch(9, &attached.watch_token).unwrap();
    lease.revoke(Reason::Disabled);
    let mut panel = "foreign";
    assert!(
        pending
            .commit(|| {
                panel = "Gentle";
                Ok(())
            })
            .is_err()
    );
    assert_eq!(panel, "foreign");
    assert_eq!(
        watch
            .recv_timeout(std::time::Duration::from_secs(3))
            .expect("disabled revocation was not delivered within3s"),
        Reason::Disabled
    );
    assert!(lease.attach(4, &attached.next_token, "session").is_err());
}
#[test]
fn acknowledged_detach_parks_once_and_late_eof_cannot_revoke_successor() {
    let lease = Lease::default();
    let token = lease.begin_launch().unwrap();
    let first = lease.attach(1, &token, "session").unwrap();
    assert!(lease.attach(2, &first.next_token, "session").is_err());
    assert!(lease.attach(2, &token, "session").is_err());
    let old = lease
        .admit(1, &first.generation, 1, Outcome::Snapshot)
        .unwrap();
    let detach = lease
        .admit(1, &first.generation, 2, Outcome::Detach)
        .unwrap();
    detach.commit(|| Ok(())).unwrap();
    assert!(!lease.disconnected(1));
    let next = lease.attach(2, &first.next_token, "session").unwrap();
    assert!(!lease.disconnected(1));
    let mut panel = "successor";
    assert!(
        old.commit(|| {
            panel = "old";
            Ok(())
        })
        .is_err()
    );
    lease
        .admit(2, &next.generation, 1, Outcome::Snapshot)
        .unwrap()
        .commit(|| {
            panel = "new";
            Ok(())
        })
        .unwrap();
    assert_eq!(panel, "new");
}
#[test]
fn unexpected_eof_revokes_queued_output_successor_and_watch() {
    let lease = Lease::default();
    let token = lease.begin_launch().unwrap();
    let first = lease.attach(1, &token, "session").unwrap();
    let update = lease
        .admit(1, &first.generation, 1, Outcome::Snapshot)
        .unwrap();
    let watch = lease.watch(9, &first.watch_token).unwrap();
    assert!(lease.watch(9, &first.watch_token).is_err());
    assert!(lease.disconnected(1));
    assert_eq!(
        watch
            .recv_timeout(std::time::Duration::from_secs(3))
            .expect("publisher EOF revocation was not delivered within3s"),
        Reason::Failed
    );
    assert!(update.commit(|| Ok(())).is_err());
    assert!(lease.attach(2, &first.next_token, "session").is_err());
}

#[test]
fn parked_successor_cannot_attach_after_the_owning_pty_ends() {
    use std::sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    };
    let lease = Lease::default();
    let live = Arc::new(AtomicBool::new(true));
    lease.set_lifetime({
        let live = live.clone();
        Arc::new(move || live.load(Ordering::Acquire))
    });
    let token = lease.begin_launch().unwrap();
    let attached = lease.attach(1, &token, "owner").unwrap();
    lease
        .admit(1, &attached.generation, 1, Outcome::Detach)
        .unwrap()
        .commit(|| Ok(()))
        .unwrap();
    live.store(false, Ordering::Release);
    assert!(lease.attach(2, &attached.next_token, "successor").is_err());
}

#[test]
fn watch_registering_after_detach_receives_expected_replacement_once() {
    let lease = Lease::default();
    let token = lease.begin_launch().unwrap();
    let attached = lease.attach(1, &token, "owner").unwrap();
    lease
        .admit(1, &attached.generation, 1, Outcome::Detach)
        .unwrap()
        .commit(|| Ok(()))
        .unwrap();
    let watch = lease.watch(2, &attached.watch_token).unwrap();
    assert_eq!(
        watch
            .recv_timeout(std::time::Duration::from_secs(3))
            .expect("late replacement watch was not delivered within3s"),
        Reason::Replaced
    );
    assert!(lease.watch(2, &attached.watch_token).is_err());
    assert!(lease.attach(3, &attached.next_token, "next").is_ok());
}

#[test]
fn sequence_admission_and_commit_each_reject_replayed_or_reordered_effects() {
    let lease = Lease::default();
    let token = lease.begin_launch().unwrap();
    let attached = lease.attach(1, &token, "owner").unwrap();
    let first = lease
        .admit(1, &attached.generation, 1, Outcome::Snapshot)
        .unwrap();
    assert!(
        lease
            .admit(1, &attached.generation, 1, Outcome::Snapshot)
            .is_err()
    );
    let third = lease
        .admit(1, &attached.generation, 3, Outcome::Snapshot)
        .unwrap();
    assert!(
        lease
            .admit(1, &attached.generation, 2, Outcome::Snapshot)
            .is_err()
    );
    let mut document = "old";
    third
        .commit(|| {
            document = "third";
            Ok(())
        })
        .unwrap();
    assert!(
        first
            .commit(|| {
                document = "replayed";
                Ok(())
            })
            .is_err()
    );
    assert_eq!(document, "third");
}
