//! Bounded wire transport and Retry-After decoding (D135).

use std::{
    io::Read,
    time::{Duration, SystemTime},
};

const MAX_BODY: u64 = 1 << 20;

/// One GET returns only status, decoded provider delay and body.
pub(super) trait Transport {
    fn get(&self, url: &str, headers: &[(&str, String)]) -> Result<(u16, Option<u64>, String), ()>;
}

pub(super) struct Https;

impl Transport for Https {
    fn get(&self, url: &str, headers: &[(&str, String)]) -> Result<(u16, Option<u64>, String), ()> {
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(15)))
            .max_redirects(0)
            .http_status_as_error(false)
            .build()
            .into();
        let mut request = agent.get(url);
        for (name, value) in headers {
            request = request.header(*name, value);
        }
        let mut response = request.call().map_err(|_| ())?;
        let status = response.status().as_u16();
        let retry_after = response
            .headers()
            .get("retry-after")
            .and_then(|value| value.to_str().ok())
            .and_then(|value| retry_after(value, SystemTime::now()));
        let mut body = String::new();
        response
            .body_mut()
            .as_reader()
            .take(MAX_BODY)
            .read_to_string(&mut body)
            .map_err(|_| ())?;
        Ok((status, retry_after, body))
    }
}

/// HTTP-date waits round upward: truncation must not make the next request precede the date.
pub(super) fn retry_after(value: &str, now: SystemTime) -> Option<u64> {
    let value = value.trim();
    if let Ok(seconds) = value.parse::<u64>() {
        return Some(seconds);
    }
    let until = httpdate::parse_http_date(value).ok()?;
    let wait = until.duration_since(now).unwrap_or_default();
    Some(
        wait.as_secs()
            .saturating_add(u64::from(wait.subsec_nanos() > 0)),
    )
}
