//! Private transport preserves helper input bytes and bounds each ordinary exchange.
use super::Producer;
use crate::gentle::MAX_REQUEST;
#[cfg(unix)]
use interprocess::local_socket::traits::Stream as _;
use serde_json::Value;
use std::io::{self, Read, Write};
use std::time::Duration;

impl Producer {
    pub fn gentle_exchange(&mut self, line: &[u8], watch: bool) -> io::Result<Value> {
        crate::gentle::Request::parse(line)
            .map_err(|why| io::Error::new(io::ErrorKind::InvalidInput, why))?;
        let timeout = (!watch).then_some(Duration::from_secs(2));
        let deadline = std::time::Instant::now() + Duration::from_secs(2);
        self.stream.set_recv_timeout(timeout)?;
        self.stream.set_send_timeout(Some(Duration::from_secs(2)))?;
        self.stream.write_all(line)?;
        self.stream.write_all(b"\n")?;
        self.stream.flush()?;
        let mut bytes = Vec::new();
        loop {
            if !watch {
                let remaining = deadline
                    .checked_duration_since(std::time::Instant::now())
                    .ok_or_else(|| {
                        io::Error::new(io::ErrorKind::TimedOut, "Gentle response deadline")
                    })?;
                self.stream.set_recv_timeout(Some(remaining))?;
            }
            let mut byte = [0];
            match self.stream.read(&mut byte) {
                Ok(0) => {
                    return Err(io::Error::new(
                        io::ErrorKind::UnexpectedEof,
                        "Gentle connection ended",
                    ));
                }
                Ok(_) if byte[0] == b'\n' => break,
                Ok(_) if bytes.len() < MAX_REQUEST => bytes.push(byte[0]),
                Ok(_) => {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidData,
                        "Gentle response too large",
                    ));
                }
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(e),
            }
        }
        serde_json::from_slice(&bytes)
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "invalid Gentle response"))
    }
}
