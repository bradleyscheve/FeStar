//! Finding out whether a newer FeStar has been released on GitHub.

use serde_json::Value;

use crate::http::HttpClient;
use crate::{Error, Result};

/// The page that lists the newest release.
pub const LATEST_URL: &str = "https://api.github.com/repos/bradleyscheve/FeStar/releases/latest";

/// A release newer than the running program.
#[derive(Debug, Clone, PartialEq)]
pub struct Update {
    /// The new version, without a leading "v".
    pub version: String,
    /// Where to download the file for this computer.
    pub asset_url: String,
    /// Where to download that file's SHA-256 checksum (`<file>.sha256`).
    pub checksum_url: String,
    /// The release's web page.
    pub page_url: String,
}

fn numbers(version: &str) -> Vec<u64> {
    version
        .trim()
        .trim_start_matches('v')
        .split('.')
        .map(|p| {
            p.chars()
                .take_while(char::is_ascii_digit)
                .collect::<String>()
                .parse()
                .unwrap_or(0)
        })
        .collect()
}

/// True if `latest` is a higher version number than `current`.
pub fn is_newer(latest: &str, current: &str) -> bool {
    let (mut a, mut b) = (numbers(latest), numbers(current));
    let n = a.len().max(b.len());
    a.resize(n, 0);
    b.resize(n, 0);
    a > b
}

/// Read GitHub's answer. `asset` is the name of the file for this computer.
pub fn parse_latest(json: &str, current: &str, asset: &str) -> Result<Option<Update>> {
    let v: Value = serde_json::from_str(json).map_err(|e| Error::Parse(e.to_string()))?;
    let tag = v["tag_name"]
        .as_str()
        .ok_or_else(|| Error::Parse("the release has no version".into()))?;
    if !is_newer(tag, current) {
        return Ok(None);
    }
    let url_of = |name: &str| {
        v["assets"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|a| a["name"].as_str() == Some(name))
            .and_then(|a| a["browser_download_url"].as_str())
            .map(str::to_string)
    };
    // A release whose build has not finished has no file (or no checksum)
    // yet: not an update yet. Without a checksum the download can't be
    // checked, so it is never installed.
    let (Some(asset_url), Some(checksum_url)) = (url_of(asset), url_of(&checksum_name(asset)))
    else {
        return Ok(None);
    };
    Ok(Some(Update {
        version: tag.trim_start_matches('v').to_string(),
        asset_url,
        checksum_url,
        page_url: v["html_url"].as_str().unwrap_or_default().to_string(),
    }))
}

/// The name of the checksum file published next to `asset`.
pub fn checksum_name(asset: &str) -> String {
    format!("{asset}.sha256")
}

/// The SHA-256 of `data` as 64 lowercase hex digits.
pub fn sha256_hex(data: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(data)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Check a download against the text of its `.sha256` file, which holds the
/// checksum first (`sha256sum` style: `<hex>  <file name>`).
pub fn verify(data: &[u8], checksum_file: &str) -> Result<()> {
    let expected = checksum_file
        .split_whitespace()
        .next()
        .map(str::to_ascii_lowercase)
        .filter(|h| h.len() == 64 && h.bytes().all(|b| b.is_ascii_hexdigit()))
        .ok_or_else(|| Error::Parse("the release's checksum file couldn't be read".into()))?;
    if sha256_hex(data) != expected {
        return Err(Error::Network(
            "the downloaded file doesn't match the release's checksum; it may be \
             damaged or incomplete, so it was not installed"
                .into(),
        ));
    }
    Ok(())
}

/// Ask GitHub for the newest release. `None` if this one is the newest.
pub fn check(http: &dyn HttpClient, current: &str, asset: &str) -> Result<Option<Update>> {
    let json =
        http.get_text_with_headers(LATEST_URL, &[("Accept", "application/vnd.github+json")])?;
    parse_latest(&json, current, asset)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_versions() {
        assert!(is_newer("v0.8.0", "0.7.2"));
        assert!(is_newer("0.10.0", "0.9.9"));
        assert!(!is_newer("v0.7.2", "0.7.2"));
        assert!(!is_newer("0.7.1", "0.7.2"));
        assert!(is_newer("1.0", "0.9.9"));
    }

    #[test]
    fn reads_a_release() {
        let json = r#"{"tag_name":"v0.8.0","html_url":"https://x/r","assets":[
            {"name":"festar.exe","browser_download_url":"https://x/festar.exe"},
            {"name":"festar.exe.sha256","browser_download_url":"https://x/festar.exe.sha256"},
            {"name":"festar-linux-x86_64.tar.gz","browser_download_url":"https://x/l.tgz"}]}"#;
        let u = parse_latest(json, "0.7.2", "festar.exe").unwrap().unwrap();
        assert_eq!(u.version, "0.8.0");
        assert_eq!(u.asset_url, "https://x/festar.exe");
        assert_eq!(u.checksum_url, "https://x/festar.exe.sha256");
        assert!(parse_latest(json, "0.8.0", "festar.exe").unwrap().is_none());
        // The Linux file is not there yet: no update is offered.
        assert!(parse_latest(json, "0.7.2", "other").unwrap().is_none());
        // A file without its checksum isn't offered either.
        assert!(
            parse_latest(json, "0.7.2", "festar-linux-x86_64.tar.gz")
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn checks_the_checksum() {
        let data = b"abc";
        let hex = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        assert_eq!(sha256_hex(data), hex);
        assert!(verify(data, &format!("{hex}  festar.exe\n")).is_ok());
        // Windows tools write upper case and "*" before the name.
        assert!(verify(data, &format!("{} *festar.exe", hex.to_uppercase())).is_ok());
        assert!(verify(b"abd", hex).is_err());
        assert!(verify(data, "").is_err());
    }
}
