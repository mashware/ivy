#![cfg(test)]
use super::*;
use std::cell::Cell;

#[test]
fn trickled_reply_spends_one_deadline_including_the_final_byte() {
    let start = Instant::now();
    let elapsed = Cell::new(Duration::ZERO);
    let mut bytes = b"{}\n".iter();
    let mut budgets = Vec::new();
    let reply = read_response(
        |byte, timeout| {
            budgets.push(timeout.unwrap());
            byte[0] = *bytes.next().unwrap();
            elapsed.set(elapsed.get() + Duration::from_millis(700));
            Ok(1)
        },
        Some(start + Duration::from_secs(2)),
        || start + elapsed.get(),
    );
    assert_eq!(reply.unwrap_err().kind(), io::ErrorKind::TimedOut);
    assert_eq!(
        budgets,
        [
            Duration::from_secs(2),
            Duration::from_millis(1300),
            Duration::from_millis(600)
        ]
    );
}

#[test]
fn complete_reply_keeps_the_next_frame_and_rejects_bad_framing() {
    for (wire, expected) in [
        (&b"{\"ok\":true}\nnext"[..], None),
        (&b"not json\n"[..], Some(io::ErrorKind::InvalidData)),
        (&b"{}"[..], Some(io::ErrorKind::UnexpectedEof)),
    ] {
        let mut wire = wire;
        let reply = read_response(|byte, _| wire.read(byte), None, Instant::now);
        if let Some(expected) = expected {
            assert_eq!(reply.unwrap_err().kind(), expected);
        } else {
            assert_eq!(reply.unwrap()["ok"], true);
            assert_eq!(wire, b"next");
        }
    }
    let mut wire = std::io::repeat(b' ');
    assert_eq!(
        read_response(|byte, _| wire.read(byte), None, Instant::now)
            .unwrap_err()
            .kind(),
        io::ErrorKind::InvalidData
    );
}

#[test]
fn watch_reply_has_no_ordinary_deadline() {
    let start = Instant::now();
    let elapsed = Cell::new(Duration::ZERO);
    let mut wire = &b"{}\n"[..];
    let reply = read_response(
        |byte, timeout| {
            assert_eq!(timeout, None);
            elapsed.set(elapsed.get() + Duration::from_secs(10));
            wire.read(byte)
        },
        None,
        || start + elapsed.get(),
    );
    assert_eq!(reply.unwrap(), serde_json::json!({}));
}

crate::windows_unix_omission!(
    buffered_terminal_reply_survives_socket_shutdown,
    "unix-only: Darwin rejects socket-option changes after Unix socket shutdown"
);

#[cfg(unix)]
#[test]
fn buffered_terminal_reply_survives_socket_shutdown() {
    use std::os::unix::net::UnixStream;

    let (reader, mut writer) = UnixStream::pair().unwrap();
    let mut stream = crate::endpoint::Stream::UdSocket(reader.into());
    stream
        .set_recv_timeout(Some(Duration::from_secs(2)))
        .unwrap();
    writer
        .write_all(b"{\"ok\":false,\"terminal\":true}\n")
        .unwrap();
    // Close the peer before reading, as a terminal refusal does. Shutting down the reader
    // instead would discard its buffered reply on Darwin (soshutdownlock_final -> sorflush).
    drop(writer);
    #[cfg(target_os = "macos")]
    assert_eq!(
        stream
            .set_recv_timeout(Some(Duration::from_millis(1500)))
            .unwrap_err()
            .raw_os_error(),
        Some(libc::EINVAL)
    );
    let reply = read_response(
        |byte, timeout| receive(&mut stream, byte, timeout),
        Some(Instant::now() + Duration::from_secs(2)),
        Instant::now,
    )
    .unwrap();
    assert_eq!(reply, serde_json::json!({"ok":false,"terminal":true}));
}
