//! Private transport preserves helper input bytes and bounds each ordinary exchange.
use super::Producer;
use crate::gentle::MAX_REQUEST;
#[cfg(unix)]
use interprocess::local_socket::traits::Stream as _;
use serde_json::Value;
use std::io::{self, Read, Write};
use std::time::{Duration, Instant};

impl Producer {
    pub fn gentle_exchange(&mut self, line: &[u8], watch: bool) -> io::Result<Value> {
        crate::gentle::Request::parse(line)
            .map_err(|why| io::Error::new(io::ErrorKind::InvalidInput, why))?;
        let timeout = (!watch).then_some(Duration::from_secs(2));
        let deadline = (!watch).then(|| Instant::now() + Duration::from_secs(2));
        self.stream.set_recv_timeout(timeout)?;
        self.stream.set_send_timeout(Some(Duration::from_secs(2)))?;
        self.stream.write_all(line)?;
        self.stream.write_all(b"\n")?;
        self.stream.flush()?;
        read_response(
            |byte, timeout| receive(&mut self.stream, byte, timeout),
            deadline,
            Instant::now,
        )
    }
}

fn expired() -> io::Error {
    io::Error::new(io::ErrorKind::TimedOut, "Gentle response deadline")
}

fn remaining(deadline: Option<Instant>, now: Instant) -> io::Result<Option<Duration>> {
    deadline
        .map(|deadline| {
            deadline
                .checked_duration_since(now)
                .filter(|duration| !duration.is_zero())
                .ok_or_else(expired)
        })
        .transpose()
}

fn read_response(
    mut read: impl FnMut(&mut [u8], Option<Duration>) -> io::Result<usize>,
    deadline: Option<Instant>,
    mut now: impl FnMut() -> Instant,
) -> io::Result<Value> {
    let mut bytes = Vec::new();
    loop {
        let timeout = remaining(deadline, now())?;
        let mut byte = [0];
        let result = read(&mut byte, timeout);
        remaining(deadline, now())?;
        match result {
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
            #[cfg(unix)]
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => continue,
            Err(e) => return Err(e),
        }
    }
    serde_json::from_slice(&bytes)
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "invalid Gentle response"))
}

fn receive(
    stream: &mut crate::endpoint::Stream,
    byte: &mut [u8],
    timeout: Option<Duration>,
) -> io::Result<usize> {
    #[cfg(windows)]
    {
        stream.set_recv_timeout(timeout)?;
        stream.read(byte)
    }
    #[cfg(unix)]
    {
        use std::os::fd::AsRawFd;
        let Some(timeout) = timeout else {
            // A watch sleeps until revocation or EOF, independently of ordinary reply deadlines.
            return stream.read(byte);
        };
        let crate::endpoint::Stream::UdSocket(socket) = stream;
        let fd = socket.inner().as_raw_fd();
        let mut poll = libc::pollfd {
            fd,
            events: libc::POLLIN,
            revents: 0,
        };
        let millis = i32::try_from(
            timeout.as_millis() + u128::from(timeout.subsec_nanos() % 1_000_000 != 0),
        )
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "Gentle deadline too large"))?;
        // Darwin rejects setsockopt after shutdown even with a complete reply buffered. Waiting
        // on readiness avoids mutating that socket; the shared deadline still bounds every byte.
        // SAFETY: the live socket owns fd, and poll points to one initialized descriptor.
        let ready = unsafe { libc::poll(&mut poll, 1, millis) };
        if ready < 0 {
            return Err(io::Error::last_os_error());
        }
        if ready == 0 {
            return Err(expired());
        }
        if poll.revents & (libc::POLLIN | libc::POLLHUP) == 0 {
            return Err(io::Error::other("Gentle socket readiness failed"));
        }
        // SAFETY: byte is writable for its declared length and fd is still owned by socket.
        // MSG_DONTWAIT also bounds a read after spurious readiness without changing stream mode.
        let count =
            unsafe { libc::recv(fd, byte.as_mut_ptr().cast(), byte.len(), libc::MSG_DONTWAIT) };
        usize::try_from(count).map_err(|_| io::Error::last_os_error())
    }
}

#[cfg(test)]
mod tests;
