//! Fetching a file whose exact contents are known beforehand (ADR-0040).
//!
//! The gateway refuses redirects, but download sites always redirect to a storage server. That is safe here for two
//! reasons: nothing about the user is sent, and a file that does not have the expected checksum is thrown away.

use sha1::Sha1;
use sha2::{Digest, Sha256};
use std::fs;
use std::io::{Read, Write};
use std::path::Path;
use std::time::Duration;

const MOST_REDIRECTS: usize = 5;
/// A slow line still gets 150 MB in this time.
const PATIENCE: Duration = Duration::from_secs(60 * 60);

pub struct Pinned<'a> {
    pub url: &'a str,
    /// The site itself and the storage servers it sends people to. Names under them count too.
    pub hosts: &'a [&'a str],
    pub checksum: Checksum<'a>,
    /// Nothing larger is ever written.
    pub max_bytes: u64,
}

/// The published checksum, in lower-case hex. SHA-1 is only for files whose publisher gives nothing better.
#[derive(Clone, Copy)]
pub enum Checksum<'a> {
    Sha256(&'a str),
    Sha1(&'a str),
}

enum Hasher {
    Sha256(Sha256),
    Sha1(Sha1),
}

impl Hasher {
    fn update(&mut self, bytes: &[u8]) {
        match self {
            Self::Sha256(h) => h.update(bytes),
            Self::Sha1(h) => h.update(bytes),
        }
    }

    fn hex(self) -> String {
        let bytes = match self {
            Self::Sha256(h) => h.finalize().to_vec(),
            Self::Sha1(h) => h.finalize().to_vec(),
        };
        bytes.iter().map(|b| format!("{b:02x}")).collect()
    }
}

/// Downloads into `to`, which appears only once the whole file has arrived and matches. `progress` is told how many
/// bytes have arrived; when it returns false the download stops.
pub fn fetch(
    file: &Pinned,
    to: &Path,
    progress: &mut dyn FnMut(u64) -> bool,
) -> Result<(), String> {
    let part = to.with_extension("part");
    let result = fetch_part(file, &part, progress)
        .and_then(|()| fs::rename(&part, to).map_err(|e| format!("could not save the file: {e}")));
    if result.is_err() {
        let _ = fs::remove_file(&part);
    }
    result
}

fn fetch_part(
    file: &Pinned,
    part: &Path,
    progress: &mut dyn FnMut(u64) -> bool,
) -> Result<(), String> {
    let mut response = open(file)?;
    let mut body = response
        .body_mut()
        .with_config()
        .limit(file.max_bytes)
        .reader();
    let mut out = fs::File::create(part).map_err(|e| format!("could not save the file: {e}"))?;
    let (mut hasher, expected) = match file.checksum {
        Checksum::Sha256(hex) => (Hasher::Sha256(Sha256::new()), hex),
        Checksum::Sha1(hex) => (Hasher::Sha1(Sha1::new()), hex),
    };
    let mut buffer = vec![0; 64 * 1024];
    let mut arrived = 0;
    loop {
        let n = body
            .read(&mut buffer)
            .map_err(|e| format!("the download broke off: {e}"))?;
        if n == 0 {
            break;
        }
        hasher.update(&buffer[..n]);
        out.write_all(&buffer[..n])
            .map_err(|e| format!("could not save the file: {e}"))?;
        arrived += n as u64;
        if !progress(arrived) {
            return Err("stopped".into());
        }
    }
    out.sync_all()
        .map_err(|e| format!("could not save the file: {e}"))?;
    if hasher.hex() != expected {
        return Err("the file that arrived is not the expected one, so it was thrown away".into());
    }
    Ok(())
}

/// Follows redirects by hand, checking every address on the way.
fn open(file: &Pinned) -> Result<ureq::http::Response<ureq::Body>, String> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .max_redirects(0)
        .http_status_as_error(false)
        .user_agent("desktop-companion")
        .timeout_connect(Some(Duration::from_secs(30)))
        .timeout_recv_response(Some(Duration::from_secs(60)))
        .timeout_global(Some(PATIENCE))
        .build()
        .into();
    let mut url = file.url.to_string();
    for _ in 0..=MOST_REDIRECTS {
        check(&url, file.hosts)?;
        let response = agent
            .get(&url)
            .call()
            .map_err(|e| format!("could not reach the download site: {e}"))?;
        match response.status().as_u16() {
            200 => return Ok(response),
            301 | 302 | 303 | 307 | 308 => {
                let next = response
                    .headers()
                    .get("location")
                    .and_then(|v| v.to_str().ok())
                    .ok_or("the download site sent us nowhere")?;
                url = if next.starts_with('/') && !next.starts_with("//") {
                    let site = url.find("://").map_or(0, |i| i + 3);
                    let end = url[site..].find('/').map_or(url.len(), |i| site + i);
                    format!("{}{next}", &url[..end])
                } else {
                    next.to_string()
                };
            }
            status => return Err(format!("the download site answered with error {status}")),
        }
    }
    Err("the download site kept sending us elsewhere".into())
}

/// https only (or this computer, for tests), at one of the expected hosts.
fn check(url: &str, hosts: &[&str]) -> Result<(), String> {
    let (_, host) = crate::parse_url(url).map_err(|e| e.to_string())?;
    let known = hosts.iter().any(|known| {
        host == *known
            || host
                .strip_suffix(known)
                .is_some_and(|front| front.ends_with('.'))
    });
    if known {
        Ok(())
    } else {
        Err(format!(
            "the download site sent us to {host}, which is not expected"
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;
    use std::thread;

    const HELLO: &str = "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824";

    /// Answers one request per reply, on this computer.
    fn serve(replies: Vec<String>) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/file", listener.local_addr().unwrap());
        thread::spawn(move || {
            for reply in replies {
                let (mut stream, _) = listener.accept().unwrap();
                let _ = stream.read(&mut [0; 4096]);
                let _ = stream.write_all(reply.as_bytes());
            }
        });
        url
    }

    fn ok(body: &str) -> String {
        format!(
            "HTTP/1.1 200 OK\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
            body.len()
        )
    }

    fn moved(to: &str) -> String {
        format!(
            "HTTP/1.1 302 Found\r\nlocation: {to}\r\ncontent-length: 0\r\nconnection: close\r\n\r\n"
        )
    }

    /// Fetches into a folder of its own. Returns the result and what is in the folder afterwards.
    fn try_fetch(
        name: &str,
        replies: Vec<String>,
        max_bytes: u64,
    ) -> (Result<(), String>, Vec<String>) {
        let dir =
            std::env::temp_dir().join(format!("deskmuse-fetch-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let url = serve(replies);
        let file = Pinned {
            url: &url,
            hosts: &["127.0.0.1"],
            checksum: Checksum::Sha256(HELLO),
            max_bytes,
        };
        let result = fetch(&file, &dir.join("got.bin"), &mut |_| name != "stopped");
        let left = fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        fs::remove_dir_all(&dir).unwrap();
        (result, left)
    }

    #[test]
    fn a_matching_file_is_kept_even_after_a_redirect() {
        let (result, left) = try_fetch("good", vec![moved("/elsewhere"), ok("hello")], 100);
        assert_eq!(result, Ok(()));
        assert_eq!(left, ["got.bin"]);
    }

    #[test]
    fn anything_else_leaves_nothing_behind() {
        for (name, replies, max, why) in [
            ("changed", vec![ok("hellO")], 100, "not the expected one"),
            ("too-big", vec![ok("hello")], 3, "broke off"),
            ("stopped", vec![ok("hello")], 100, "stopped"),
            (
                "missing",
                vec!["HTTP/1.1 404 No\r\ncontent-length: 0\r\nconnection: close\r\n\r\n".into()],
                100,
                "404",
            ),
            (
                "away",
                vec![moved("https://elsewhere.example/x")],
                100,
                "elsewhere.example",
            ),
            (
                "cut",
                vec!["HTTP/1.1 200 OK\r\ncontent-length: 9\r\nconnection: close\r\n\r\nhel".into()],
                100,
                "broke off",
            ),
            ("loop", vec![moved("/a"); 6], 100, "kept sending"),
        ] {
            let (result, left) = try_fetch(name, replies, max);
            let error = result.unwrap_err();
            assert!(error.contains(why), "{name}: {error}");
            assert!(left.is_empty(), "{name} left {left:?}");
        }
    }

    #[test]
    fn only_expected_hosts_over_https() {
        let hosts = ["hf.co"];
        assert!(check("https://cas.xethub.hf.co/x", &hosts).is_ok());
        assert!(check("https://hf.co/x", &hosts).is_ok());
        assert!(check("https://evilhf.co/x", &hosts).is_err());
        assert!(check("http://hf.co/x", &hosts).is_err());
    }
}
