#![cfg(test)]
//! Unix tests exercise real local sockets; Windows requires its native HWND service fixture.
use super::*;
use crate::Producer;
use panel_contract::PanelDir;
use std::time::Instant;
fn call(producer: &mut Producer, value: Value) -> Value {
    producer
        .gentle_exchange(&serde_json::to_vec(&value).unwrap(), false)
        .unwrap()
}
fn until(mut condition: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(3);
    while !condition() {
        assert!(
            Instant::now() < deadline,
            "native transport did not reach checkpoint"
        );
        std::thread::sleep(Duration::from_millis(1));
    }
}
#[test]
fn native_queued_write_is_refused_after_disable_without_a_document_effect() {
    let dir = PanelDir::create().unwrap();
    let (sender, inbox) = sync_channel(8);
    let channel = Channel::open(dir.path(), dir.id(), sender, Arc::new(|| {})).unwrap();
    let lease = channel.gentle_lease();
    let token = lease.begin_launch().unwrap();
    let mut producer = Producer::of(dir.path(), dir.id()).unwrap();
    let attached = call(
        &mut producer,
        json!({"tool":"gentle_attach","v":1,"token":token,"session":"owner"}),
    );
    assert_eq!(attached["ok"], true, "{attached}");
    let update = std::thread::spawn(move || {
        call(
            &mut producer,
            json!({"tool":"gentle_update","v":1,"generation":attached["generation"],"sequence":1,"outcome":"snapshot","document":{"v":1,"phase":"Gentle","stale_after_minutes":1,"lines":[{"text":"must never appear"}]}}),
        )
    });
    let delivery = inbox.recv_timeout(Duration::from_secs(2)).unwrap();
    lease.revoke(Reason::Disabled);
    let What::GentleUpdate { permit, panel } = delivery.what else {
        panic!("expected private publication");
    };
    let mut visible = "foreign".to_owned();
    let result = permit.commit(|| {
        visible = panel_contract::serialize(&panel.unwrap()).unwrap();
        Ok(())
    });
    delivery
        .answer
        .send(result.map_or_else(Answer::Refused, |_| Answer::Taken))
        .unwrap();
    assert_eq!(visible, "foreign");
    assert_eq!(update.join().unwrap()["terminal"], true);
}
#[test]
fn native_watch_revokes_and_threads_end_after_public_directory_removal() {
    let dir = PanelDir::create().unwrap();
    let (sender, inbox) = sync_channel(8);
    let channel = Channel::open(dir.path(), dir.id(), sender, Arc::new(|| {})).unwrap();
    let alive = channel.alive.clone();
    let lease = channel.gentle_lease();
    let token = lease.begin_launch().unwrap();
    let mut producer = Producer::of(dir.path(), dir.id()).unwrap();
    let attached = call(
        &mut producer,
        json!({"tool":"gentle_attach","v":1,"token":token,"session":"owner"}),
    );
    assert_eq!(attached["ok"], true, "{attached}");
    let mut watcher = Producer::of(dir.path(), dir.id()).unwrap();
    let (answered, event) = sync_channel(1);
    let watch = std::thread::spawn(move || {
        let line = serde_json::to_vec(
            &json!({"tool":"gentle_watch","v":1,"watch_token":attached["watch_token"]}),
        )
        .unwrap();
        answered.send(watcher.gentle_exchange(&line, true)).unwrap();
    });
    until(|| lease.watching());
    drop(dir);
    drop(channel);
    let event = event.recv_timeout(Duration::from_secs(2)).unwrap().unwrap();
    assert_eq!(event["event"], "revoked");
    assert_eq!(event["reason"], "closed");
    watch.join().unwrap();
    drop(producer);
    drop(inbox);
    until(|| alive.load(Ordering::Acquire) == 0);
}
#[test]
fn native_watch_eof_revokes_its_publisher_successor() {
    let dir = PanelDir::create().unwrap();
    let (sender, inbox) = sync_channel(8);
    let channel = Channel::open(dir.path(), dir.id(), sender, Arc::new(|| {})).unwrap();
    let lease = channel.gentle_lease();
    let token = lease.begin_launch().unwrap();
    let mut producer = Producer::of(dir.path(), dir.id()).unwrap();
    let attached = call(
        &mut producer,
        json!({"tool":"gentle_attach","v":1,"token":token,"session":"owner"}),
    );
    let mut stream = endpoint::connect(dir.path(), dir.id()).unwrap();
    let mut line = serde_json::to_vec(
        &json!({"tool":"gentle_watch","v":1,"watch_token":attached["watch_token"]}),
    )
    .unwrap();
    line.push(b'\n');
    stream.write_all(&line).unwrap();
    until(|| lease.watching());
    drop(stream);
    until(|| !lease.registered());
    assert!(
        lease
            .attach(9, attached["next_token"].as_str().unwrap(), "next")
            .is_err()
    );
    drop(inbox);
}

#[test]
fn publisher_eof_while_update_is_queued_revokes_before_ui_cleanup() {
    let dir = PanelDir::create().unwrap();
    let (sender, inbox) = sync_channel(8);
    let channel = Channel::open(dir.path(), dir.id(), sender, Arc::new(|| {})).unwrap();
    let lease = channel.gentle_lease();
    let token = lease.begin_launch().unwrap();
    let mut stream = endpoint::connect(dir.path(), dir.id()).unwrap();
    stream
        .set_recv_timeout(Some(Duration::from_secs(2)))
        .unwrap();
    let mut attach =
        serde_json::to_vec(&json!({"tool":"gentle_attach","v":1,"token":token,"session":"owner"}))
            .unwrap();
    attach.push(b'\n');
    stream.write_all(&attach).unwrap();
    let mut bytes = Vec::new();
    let mut byte = [0];
    loop {
        assert_eq!(stream.read(&mut byte).unwrap(), 1);
        if byte[0] == b'\n' {
            break;
        }
        bytes.push(byte[0]);
    }
    let attached: Value = serde_json::from_slice(&bytes).unwrap();
    let mut update = serde_json::to_vec(&json!({"tool":"gentle_update","v":1,"generation":attached["generation"],"sequence":1,"outcome":"snapshot","document":{"v":1,"phase":"Gentle","stale_after_minutes":1,"lines":[{"text":"late"}]}})).unwrap();
    update.push(b'\n');
    stream.write_all(&update).unwrap();
    let delivery = inbox.recv_timeout(Duration::from_secs(2)).unwrap();
    drop(stream);
    until(|| !lease.registered());
    let What::GentleUpdate { permit, .. } = delivery.what else {
        panic!("expected update");
    };
    let mut document = "foreign";
    assert!(
        permit
            .commit(|| {
                document = "late";
                Ok(())
            })
            .is_err()
    );
    assert_eq!(document, "foreign");
    drop(inbox);
}
