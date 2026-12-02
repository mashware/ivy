//! One publisher and one watch, scoped only by the inherited authenticated endpoint.
use panel_control::{
    Producer,
    gentle::{MAX_REQUEST, Request},
};
use std::{
    io::{self, BufRead, Write},
    sync::{Arc, Mutex},
};

pub(super) fn run(mut input: impl BufRead, output: impl Write + Send + 'static) -> io::Result<()> {
    let output = Arc::new(Mutex::new(output));
    let mut producer = Producer::of_this_pane()?;
    let mut attached = false;
    while let Some(line) = frame(&mut input)? {
        let request = Request::parse(&line)
            .map_err(|why| io::Error::new(io::ErrorKind::InvalidInput, why))?;
        if matches!(request, Request::Watch { .. })
            || matches!(request, Request::Attach { .. }) == attached
        {
            emit(
                &output,
                &serde_json::json!({"ok":false,"terminal":true,"error":"invalid Gentle helper operation"}),
            )?;
            return Ok(());
        }
        let reply = producer.gentle_exchange(&line, false)?;
        let succeeded = reply["ok"] == true;
        if matches!(request, Request::Attach { .. }) && succeeded {
            let token = reply["watch_token"]
                .as_str()
                .ok_or_else(|| {
                    io::Error::new(io::ErrorKind::InvalidData, "missing Gentle watch token")
                })?
                .to_owned();
            let mut watch = Producer::of_this_pane()?;
            let output = output.clone();
            std::thread::Builder::new()
                .name("Gentle revocation".into())
                .spawn(move || {
                    let line = serde_json::to_vec(
                        &serde_json::json!({"tool":"gentle_watch","v":1,"watch_token":token}),
                    )
                    .expect("fixed watch envelope");
                    let event = watch.gentle_exchange(&line, true).unwrap_or_else(
                        |_| serde_json::json!({"ok":true,"event":"revoked","reason":"failed"}),
                    );
                    let event = if event["event"] == "revoked" {
                        event
                    } else {
                        serde_json::json!({"ok":true,"event":"revoked","reason":"failed"})
                    };
                    let _ = emit(&output, &event);
                })?;
            attached = true;
        }
        emit(&output, &reply)?;
        if !succeeded {
            return Ok(());
        }
    }
    Ok(())
}
fn emit(output: &Arc<Mutex<impl Write>>, reply: &serde_json::Value) -> io::Result<()> {
    let mut output = output
        .lock()
        .map_err(|_| io::Error::other("Gentle output unavailable"))?;
    serde_json::to_writer(&mut *output, reply)?;
    output.write_all(b"\n")?;
    output.flush()
}
fn frame(input: &mut impl BufRead) -> io::Result<Option<Vec<u8>>> {
    let mut line = Vec::new();
    loop {
        let chunk = input.fill_buf()?;
        if chunk.is_empty() {
            return if line.is_empty() {
                Ok(None)
            } else {
                Err(io::Error::new(
                    io::ErrorKind::UnexpectedEof,
                    "unterminated Gentle input",
                ))
            };
        }
        let end = chunk.iter().position(|b| *b == b'\n');
        let take = end.unwrap_or(chunk.len());
        if take > MAX_REQUEST - line.len() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Gentle input too large",
            ));
        }
        line.extend_from_slice(&chunk[..take]);
        input.consume(take + usize::from(end.is_some()));
        if end.is_some() {
            return Ok(Some(line));
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn input_is_bounded_before_parsing_and_needs_newline() {
        assert!(frame(&mut &vec![b'x'; MAX_REQUEST + 1][..]).is_err());
        assert!(frame(&mut &b"{}"[..]).is_err());
        assert_eq!(frame(&mut &b"{}\n"[..]).unwrap().unwrap(), b"{}");
    }
}
