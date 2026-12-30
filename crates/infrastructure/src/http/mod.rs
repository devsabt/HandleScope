//! A small, strict HTTP client shared by the providers.

use std::{
    fmt,
    time::{Duration, SystemTime},
};

use handlescout_domain::errors::ProviderError;
use reqwest::{StatusCode, header::HeaderMap, redirect::Policy};

const MAX_BODY_BYTES: usize = 1024 * 1024;

/// A credential that never appears in debug output or logs.
#[derive(Clone)]
pub struct Secret(String);

impl Secret {
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }
    pub(crate) fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Secret(***)")
    }
}

pub(crate) struct Response {
    pub status: u16,
    pub headers: HeaderMap,
    pub body: Vec<u8>,
}

impl Response {
    pub fn json(&self) -> Result<serde_json::Value, ProviderError> {
        serde_json::from_slice(&self.body)
            .map_err(|_| ProviderError::UnexpectedResponse("body is not JSON".into()))
    }

    /// Maps statuses that mean the same thing on every platform.
    pub fn check_common(&self) -> Result<(), ProviderError> {
        match self.status {
            401 => Err(ProviderError::Unauthorized),
            429 => Err(self.rate_limited()),
            403 if self.quota_exhausted() => Err(self.rate_limited()),
            403 => Err(ProviderError::Forbidden),
            500..=599 => Err(ProviderError::Server(self.status)),
            _ => Ok(()),
        }
    }

    pub fn rate_limited(&self) -> ProviderError {
        ProviderError::RateLimited {
            retry_after: self.retry_after(),
        }
    }

    pub fn unexpected(&self) -> ProviderError {
        ProviderError::UnexpectedResponse(format!("HTTP {}", self.status))
    }

    fn header_number(&self, name: &str) -> Option<u64> {
        self.headers.get(name)?.to_str().ok()?.parse().ok()
    }

    fn quota_exhausted(&self) -> bool {
        self.header_number("x-ratelimit-remaining") == Some(0)
            || self.headers.contains_key("retry-after")
    }

    fn retry_after(&self) -> Option<Duration> {
        if let Some(seconds) = self.header_number("retry-after") {
            return Some(Duration::from_secs(seconds));
        }
        let reset = self
            .header_number("x-ratelimit-reset")
            .or_else(|| self.header_number("x-rate-limit-reset"))?;
        let now = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .ok()?;
        Some(Duration::from_secs(reset).saturating_sub(now))
    }
}

#[derive(Clone)]
pub struct HttpClient {
    inner: reqwest::Client,
}

impl HttpClient {
    pub fn new(timeout: Duration) -> Result<Self, ProviderError> {
        reqwest::Client::builder()
            .timeout(timeout)
            .redirect(Policy::none())
            .user_agent(concat!("handlescout/", env!("CARGO_PKG_VERSION")))
            .build()
            .map(|inner| Self { inner })
            .map_err(|e| ProviderError::Network(e.to_string()))
    }

    pub(crate) async fn get(
        &self,
        url: &str,
        query: &[(&str, &str)],
        headers: &[(&str, &str)],
    ) -> Result<Response, ProviderError> {
        let mut request = self.inner.get(url);
        if !query.is_empty() {
            let url = reqwest::Url::parse_with_params(url, query)
                .map_err(|_| ProviderError::UnexpectedResponse("bad request URL".into()))?;
            request = self.inner.get(url);
        }
        for (name, value) in headers {
            request = request.header(*name, *value);
        }
        let mut reply = request.send().await.map_err(transport)?;
        let status: StatusCode = reply.status();
        let headers = reply.headers().clone();
        let mut body = Vec::new();
        while let Some(chunk) = reply.chunk().await.map_err(transport)? {
            if body.len() + chunk.len() > MAX_BODY_BYTES {
                return Err(ProviderError::UnexpectedResponse("body too large".into()));
            }
            body.extend_from_slice(&chunk);
        }
        Ok(Response {
            status: status.as_u16(),
            headers,
            body,
        })
    }
}

/// URLs are stripped so query values never reach logs.
fn transport(error: reqwest::Error) -> ProviderError {
    if error.is_timeout() {
        ProviderError::Timeout
    } else {
        ProviderError::Network(error.without_url().to_string())
    }
}
