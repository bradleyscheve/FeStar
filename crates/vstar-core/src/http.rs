//! A tiny HTTP abstraction so data sources can be tested with fixture files
//! instead of live web services.

use std::time::Duration;

use crate::{Error, Result};

pub trait HttpClient: Send + Sync {
    /// Fetch `url` and return the response body as text.
    fn get_text(&self, url: &str) -> Result<String>;

    /// Like `get_text`, with extra request `headers` (for authenticated APIs).
    fn get_text_with_headers(&self, _url: &str, _headers: &[(&str, &str)]) -> Result<String> {
        Err(Error::Network(
            "this HTTP client can't send custom headers".into(),
        ))
    }

    /// Fetch `url` and return the response body as raw bytes (images).
    fn get_bytes(&self, _url: &str) -> Result<Vec<u8>> {
        Err(Error::Network(
            "this HTTP client can't download binary files".into(),
        ))
    }

    /// Like `get_bytes`, with extra request `headers`.
    fn get_bytes_with_headers(&self, url: &str, _headers: &[(&str, &str)]) -> Result<Vec<u8>> {
        self.get_bytes(url)
    }

    /// POST a JSON `body` to `url` with extra `headers` and return the
    /// response body. On an error status the returned error includes the
    /// server's explanation, which AI providers use for "invalid API key"
    /// and "rate limited" messages.
    fn post_json(&self, _url: &str, _headers: &[(&str, &str)], _body: &str) -> Result<String> {
        Err(Error::Network(
            "this HTTP client can't send POST requests".into(),
        ))
    }

    /// POST `application/x-www-form-urlencoded` fields and return the
    /// response body (used for programs on this computer, such as Stellarium).
    fn post_form(&self, url: &str, fields: &[(&str, &str)]) -> Result<String> {
        self.post_form_with_headers(url, fields, &[])
    }

    /// Like `post_form_with_headers`, returning the raw bytes of the answer
    /// (for files).
    fn post_form_bytes_with_headers(
        &self,
        _url: &str,
        _fields: &[(&str, &str)],
        _headers: &[(&str, &str)],
    ) -> Result<Vec<u8>> {
        Err(Error::Network(
            "this HTTP client can't send POST requests".into(),
        ))
    }

    /// Like `post_form`, with extra request `headers`.
    fn post_form_with_headers(
        &self,
        _url: &str,
        _fields: &[(&str, &str)],
        _headers: &[(&str, &str)],
    ) -> Result<String> {
        Err(Error::Network(
            "this HTTP client can't send POST requests".into(),
        ))
    }
}

/// A network failure, with its cause. reqwest's own message ("error sending
/// request for url ...") leaves out why it failed, so the chain of causes
/// is added, and a time-out gets a plain explanation.
fn network_error(e: reqwest::Error) -> Error {
    let mut text = e.to_string();
    let mut cause = std::error::Error::source(&e);
    while let Some(c) = cause {
        let c_text = c.to_string();
        if !text.contains(&c_text) {
            text.push_str(": ");
            text.push_str(&c_text);
        }
        cause = c.source();
    }
    if e.is_timeout() {
        text.push_str(" (the server took too long to answer; it may be busy, try again later)");
    } else if e.is_connect() {
        text.push_str(" (couldn't connect to the server; check the internet connection, or the server may be down)");
    }
    Error::Network(text)
}

/// The real client, backed by `reqwest`. It uses the operating system's TLS
/// and certificate store (SChannel on Windows) and its proxy settings.
pub struct ReqwestClient {
    inner: reqwest::blocking::Client,
}

impl ReqwestClient {
    pub fn new() -> Result<Self> {
        Self::with_timeout(Duration::from_secs(120))
    }

    /// A client that allows each request `timeout` from start to finish,
    /// for large downloads such as a new version of FeStar.
    pub fn with_timeout(timeout: Duration) -> Result<Self> {
        let inner = reqwest::blocking::Client::builder()
            .user_agent(concat!("FeStar/", env!("CARGO_PKG_VERSION")))
            .connect_timeout(Duration::from_secs(30))
            .timeout(timeout)
            // Some sites (AVSpec) tie a form to a cookie set when it is shown.
            .cookie_store(true)
            .build()
            .map_err(network_error)?;
        Ok(Self { inner })
    }
}

impl HttpClient for ReqwestClient {
    fn get_text(&self, url: &str) -> Result<String> {
        let resp = self.inner.get(url).send().map_err(network_error)?;
        let status = resp.status();
        if !status.is_success() {
            return Err(Error::Network(format!(
                "server answered {status} for {url}"
            )));
        }
        resp.text().map_err(network_error)
    }

    fn get_text_with_headers(&self, url: &str, headers: &[(&str, &str)]) -> Result<String> {
        let mut req = self.inner.get(url);
        for (name, value) in headers {
            req = req.header(*name, *value);
        }
        let resp = req.send().map_err(network_error)?;
        let status = resp.status();
        let text = resp.text().map_err(network_error)?;
        if !status.is_success() {
            let detail: String = text.chars().take(400).collect();
            return Err(Error::Network(format!(
                "the server answered {status}: {detail}"
            )));
        }
        Ok(text)
    }

    fn get_bytes(&self, url: &str) -> Result<Vec<u8>> {
        let resp = self.inner.get(url).send().map_err(network_error)?;
        let status = resp.status();
        if !status.is_success() {
            return Err(Error::Network(format!(
                "server answered {status} for {url}"
            )));
        }
        resp.bytes().map(|b| b.to_vec()).map_err(network_error)
    }

    fn get_bytes_with_headers(&self, url: &str, headers: &[(&str, &str)]) -> Result<Vec<u8>> {
        let mut req = self.inner.get(url);
        for (name, value) in headers {
            req = req.header(*name, *value);
        }
        let resp = req.send().map_err(network_error)?;
        let status = resp.status();
        if !status.is_success() {
            return Err(Error::Network(format!(
                "server answered {status} for {url}"
            )));
        }
        resp.bytes().map(|b| b.to_vec()).map_err(network_error)
    }

    fn post_json(&self, url: &str, headers: &[(&str, &str)], body: &str) -> Result<String> {
        let mut req = self
            .inner
            .post(url)
            .header("content-type", "application/json")
            .body(body.to_string());
        for (name, value) in headers {
            req = req.header(*name, *value);
        }
        let resp = req.send().map_err(network_error)?;
        let status = resp.status();
        let text = resp.text().map_err(network_error)?;
        if !status.is_success() {
            let detail: String = text.chars().take(400).collect();
            return Err(Error::Network(format!(
                "the server answered {status}: {detail}"
            )));
        }
        Ok(text)
    }

    fn post_form_bytes_with_headers(
        &self,
        url: &str,
        fields: &[(&str, &str)],
        headers: &[(&str, &str)],
    ) -> Result<Vec<u8>> {
        let mut req = self.inner.post(url).form(fields);
        for (name, value) in headers {
            req = req.header(*name, *value);
        }
        let resp = req.send().map_err(network_error)?;
        let status = resp.status();
        if !status.is_success() {
            return Err(Error::Network(format!(
                "server answered {status} for {url}"
            )));
        }
        resp.bytes().map(|b| b.to_vec()).map_err(network_error)
    }

    fn post_form_with_headers(
        &self,
        url: &str,
        fields: &[(&str, &str)],
        headers: &[(&str, &str)],
    ) -> Result<String> {
        let mut req = self.inner.post(url).form(fields);
        for (name, value) in headers {
            req = req.header(*name, *value);
        }
        let resp = req.send().map_err(network_error)?;
        let status = resp.status();
        let text = resp.text().map_err(network_error)?;
        if !status.is_success() {
            let detail: String = text.chars().take(400).collect();
            return Err(Error::Network(format!(
                "the server answered {status}: {detail}"
            )));
        }
        Ok(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn network_errors_say_why() {
        // Nothing listens on port 1, so the connection is refused.
        let err = ReqwestClient::new()
            .unwrap()
            .get_text("http://127.0.0.1:1/")
            .unwrap_err()
            .to_string();
        assert!(err.contains("couldn't connect"), "{err}");
        assert!(
            err.len() > "error sending request for url (http://127.0.0.1:1/)".len() + 20,
            "{err}"
        );
    }
}
