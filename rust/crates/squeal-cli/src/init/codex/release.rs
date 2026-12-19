//! Resolve the official release once. Neither the listing nor descriptor gets
//! to choose a download URL. Tests inject a fake curl on an isolated PATH.
use super::{
    manifest::{RuntimeError as Error, is_number},
    paths::is_version,
    publish::sha256,
};
use squeal_json::Value;
use std::io::Read;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const LATEST: &str = "https://api.github.com/repos/hearsay-tools/squeal/releases/latest";
const DESCRIPTOR: &str = "squeal-codex-runtime.json";
const ARTIFACT: &str = "squeal-codex-runtime.json.gz";

pub(super) fn version(tag: &str) -> Option<&str> {
    let v = tag.strip_prefix("squeal--v")?;
    let (plain, pre) = v.split_once('-').unwrap_or((v, ""));
    (is_version(plain)
        && (plain == v
            || !pre.is_empty()
                && pre
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-'))))
    .then_some(v)
}

fn asset(tag: &str, name: &str) -> String {
    format!("https://github.com/hearsay-tools/squeal/releases/download/{tag}/{name}")
}

pub(super) struct Release {
    pub tag: String,
    pub version: String,
    digest: String,
}
impl Release {
    pub(super) fn resolve(tag: Option<&str>, end: Instant) -> Result<Self, Error> {
        let tag = match tag {
            Some(tag) => tag.to_owned(),
            None => latest(end)?,
        };
        let v = version(&tag)
            .ok_or_else(|| Error::new("release", format!("{tag:?} is not a Squeal release tag")))?;
        let bytes = get(&asset(&tag, DESCRIPTOR), 64 * 1024, end)?;
        let d = json(&bytes, "descriptor")?;
        let hex = |val: &Value, n| {
            val.as_str().is_some_and(|s| {
                s.len() == n && s.bytes().all(|b| matches!(b,b'0'..=b'9'|b'a'..=b'f'))
            })
        };
        if !exact(&d, 6)
            || !is_number(&d["schema"], 1)
            || d["releaseTag"] != tag.as_str()
            || d["version"] != v
            || !hex(&d["releaseCommit"], 40)
            || d["artifact"] != ARTIFACT
            || !hex(&d["sha256"], 64)
        {
            return Err(Error::new(
                "descriptor",
                format!("invalid Codex runtime descriptor for {tag}"),
            ));
        }
        Ok(Self {
            version: v.into(),
            tag,
            digest: d["sha256"].as_str().unwrap().into(),
        })
    }
    pub(super) fn download(&self, end: Instant) -> Result<Vec<u8>, Error> {
        let bytes = get(&asset(&self.tag, ARTIFACT), 64 << 20, end)?;
        if sha256(&bytes) != self.digest {
            return Err(Error::new(
                "integrity",
                format!("{ARTIFACT} does not match the SHA-256 for {}", self.tag),
            ));
        }
        Ok(bytes)
    }
}

pub(super) fn json(bytes: &[u8], kind: &'static str) -> Result<Value, Error> {
    squeal_json::parse(&String::from_utf8_lossy(bytes))
        .map_err(|e| Error::new(kind, format!("{kind} is not JSON: {e}")))
}
pub(super) fn exact(v: &Value, count: usize) -> bool {
    v.as_object().is_some_and(|o| o.len() == count)
}
fn latest(end: Instant) -> Result<String, Error> {
    let listing = json(&get(LATEST, 1 << 20, end)?, "release")?;
    let tag = listing["tag_name"].as_str().unwrap_or_default();
    let names = listing["assets"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default();
    if listing["draft"].as_bool() == Some(true)
        || listing["prerelease"].as_bool() == Some(true)
        || ![ARTIFACT, DESCRIPTOR]
            .iter()
            .all(|&name| names.iter().any(|a| a["name"] == name))
    {
        return Err(Error::new(
            "release",
            format!("latest release {tag} is not a stable release with both Codex runtime assets"),
        ));
    }
    Ok(tag.to_owned())
}

pub(super) fn remaining(end: Instant) -> Result<Duration, Error> {
    end.checked_duration_since(Instant::now())
        .filter(|d| d.as_millis() > 0)
        .ok_or_else(|| Error::new("timeout", "passed its 120000 ms deadline".into()))
}

/// One GET. Ignore curlrc, never use a token, allow only HTTPS redirects and
/// independently cap stdout (older curl may not bound chunked responses).
fn get(url: &str, limit: usize, end: Instant) -> Result<Vec<u8>, Error> {
    let mut cmd = Command::new("curl");
    cmd.args([
        "--disable",
        "--silent",
        "--location",
        "--proto",
        "=https",
        "--proto-redir",
        "=https",
        "--user-agent",
        "squeal-codex-runtime",
    ]);
    if url == LATEST {
        cmd.args([
            "-H",
            "Accept: application/vnd.github+json",
            "-H",
            "X-GitHub-Api-Version: 2022-11-28",
        ]);
    } else {
        cmd.args(["-H", "Accept: application/octet-stream"]);
    }
    let network = |e: std::io::Error| Error::new("network", format!("GET {url} failed: {e}"));
    let timeout = || Error::new("timeout", format!("GET {url} timed out"));
    let mut child = cmd
        .arg("--max-time")
        .arg(format!("{:.3}", remaining(end)?.as_secs_f64()))
        .arg("--max-filesize")
        .arg(limit.to_string())
        .args(["--write-out", "%{http_code}", url])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(network)?;
    let stdout = child.stdout.take().expect("piped curl output");
    let (send, recv) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut bytes = Vec::new();
        let read = stdout.take((limit + 4) as u64).read_to_end(&mut bytes);
        let _ = send.send(read.map(|_| bytes));
    });
    let status = loop {
        match child.try_wait() {
            Ok(Some(s)) => break s,
            Ok(None) if Instant::now() < end => std::thread::sleep(Duration::from_millis(5)),
            other => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(other.err().map_or_else(timeout, network));
            }
        }
    };
    let mut bytes = recv
        .recv_timeout(end.saturating_duration_since(Instant::now()))
        .map_err(|_| timeout())?
        .map_err(network)?;
    if status.code() == Some(63) || bytes.len() > limit + 3 {
        return Err(Error::new(
            "too-large",
            format!("GET {url} sent over {limit} bytes"),
        ));
    }
    if status.code() == Some(28) {
        return Err(timeout());
    }
    if !status.success() || bytes.len() < 3 {
        return Err(Error::new(
            "network",
            format!("GET {url} failed: curl {status}"),
        ));
    }
    let n = bytes.len() - 3;
    let code = std::str::from_utf8(&bytes[n..])
        .ok()
        .and_then(|v| v.parse::<u16>().ok())
        .unwrap_or_default();
    if !(200..300).contains(&code) {
        let mut e = Error::new("http", format!("GET {url} answered {code}"));
        e.transient = matches!(code, 408 | 429 | 500..);
        return Err(e);
    }
    bytes.truncate(n);
    Ok(bytes)
}
