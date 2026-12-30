use super::{Io, Options, Result, variable};

const RELEASES: &str = "https://github.com/hearsay-tools/squeal/releases";
/// What `--prerelease` alone means, as in install.sh: this very release.
const OWN: &str = env!("SQUEAL_VERSION");

pub(super) fn valid(version: &str) -> bool {
    version.len() <= 128
        && regex::Regex::new(r"\A[0-9]+\.[0-9]+\.[0-9]+(?:-[a-zA-Z0-9-]+(?:\.[a-zA-Z0-9-]+)*)?\z")
            .unwrap()
            .is_match(version)
}

// These are the two channels Squeal ships. Never guess the order of an
// unrecognized prerelease when replacing an active installation.
fn order(name: &str) -> Option<([u64; 3], bool, u64)> {
    let (version, stable, n) = match name.split_once("-beta.") {
        None => (name, true, 0),
        Some((version, n)) => (version, false, n.parse().ok()?),
    };
    let mut parts = version.split('.');
    let mut next = || parts.next()?.parse().ok();
    let core = [next()?, next()?, next()?];
    parts.next().is_none().then_some((core, stable, n))
}

pub(super) fn forward(link: &std::path::Path, target: &str) -> Result<()> {
    let from = link
        .strip_prefix("versions")?
        .to_str()
        .ok_or("invalid version")?;
    if from != target
        && !matches!((order(from), order(target)), (Some(old), Some(new)) if old < new)
    {
        return Err(format!("not replacing newer or unknown Squeal {from} with {target}").into());
    }
    Ok(())
}

pub(super) fn stable() -> bool {
    matches!(order(env!("SQUEAL_VERSION")), Some((v, true, _)) if v >= [0, 2, 0])
}

pub(super) struct Source {
    pub platform: &'static str,
    pub target: &'static str,
    pub version: Option<String>,
    pub base: String,
    pub prerelease: bool,
}
impl Source {
    pub fn new(o: &Options, io: &Io<'_>) -> Result<Self> {
        let (platform, target) = match (std::env::consts::OS, std::env::consts::ARCH) {
            ("linux", "x86_64") => ("linux-x64", "x86_64-unknown-linux-musl"),
            ("linux", "aarch64") => ("linux-arm64", "aarch64-unknown-linux-musl"),
            ("macos", "aarch64") => ("darwin-arm64", "aarch64-apple-darwin"),
            ("macos", "x86_64") => ("darwin-x64", "x86_64-apple-darwin"),
            _ => return Err("unsupported native platform".into()),
        };
        let source = o
            .source
            .clone()
            .or_else(|| variable(io, "SQUEAL_RELEASE_SOURCE"));
        let version = o
            .version
            .clone()
            .or_else(|| o.prerelease.then(|| OWN.into()));
        let base = source.unwrap_or_else(|| match &version {
            Some(v) => format!("{RELEASES}/download/squeal--v{v}"),
            None => format!("{RELEASES}/latest/download"),
        });
        Ok(Self {
            platform,
            target,
            version,
            base,
            prerelease: o.prerelease,
        })
    }
    pub fn label(&self) -> &str {
        self.version.as_deref().unwrap_or(if self.prerelease {
            "prerelease"
        } else {
            "latest stable"
        })
    }
}

use squeal_json::Value;
use std::{
    fs,
    io::Read,
    path::Path,
    process::{Command, Stdio},
};

impl Source {
    pub fn descriptor(&self) -> Result<Value> {
        let bytes = self.read(&format!("squeal-{}.sha256.json", self.platform), 65536)?;
        let desc = squeal_json::parse(std::str::from_utf8(&bytes)?)?;
        let version = desc["version"].as_str().ok_or("missing release version")?;
        if !valid(version)
            || self.version.as_ref().is_some_and(|v| v != version)
            || (self.prerelease && !version.contains('-'))
            || (self.version.is_none() && version.contains('-'))
            || desc["schemaVersion"] != 1
            || desc["platform"] != self.platform
            || desc["target"] != self.target
            || desc["tag"] != format!("squeal--v{version}").as_str()
            || desc["asset"] != self.asset().as_str()
            || !desc["commit"].as_str().is_some_and(|v| {
                v.len() == 40
                    && v.bytes()
                        .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
            })
            || !desc.as_object().is_some_and(|o| o.len() == 11)
        {
            return Err("invalid release descriptor, channel or version mismatch".into());
        }
        Ok(desc)
    }
    pub fn asset(&self) -> String {
        format!("squeal-{}.tar.gz", self.platform)
    }
    pub fn read(&self, name: &str, limit: usize) -> Result<Vec<u8>> {
        let bytes = if self.base.starts_with("https://") || self.base.starts_with("http://") {
            download(
                &format!("{}/{name}", self.base.trim_end_matches('/')),
                limit,
            )?
        } else {
            let path = Path::new(&self.base).join(name);
            if !path
                .symlink_metadata()
                .map_err(|e| format!("{}: {e}", path.display()))?
                .is_file()
            {
                return Err(format!("expected a regular file: {name}").into());
            }
            let mut out = Vec::new();
            fs::File::open(path)?
                .take(limit as u64 + 1)
                .read_to_end(&mut out)?;
            out
        };
        if bytes.len() > limit {
            return Err(format!("{name} too large").into());
        }
        Ok(bytes)
    }
}

// Like codex-runtime, use curl only as the transport. Never load curlrc or
// follow a downgrade. Unauthenticated HTTP is only for local mirrors.
fn download(url: &str, limit: usize) -> Result<Vec<u8>> {
    let local = url.strip_prefix("http://").is_some_and(|s| {
        let authority = s.split('/').next().unwrap_or_default();
        matches!(authority.split(':').next(), Some("localhost" | "127.0.0.1"))
            && !authority.contains('@')
    });
    let mut child = Command::new("curl")
        .args([
            "--disable",
            "--fail",
            "--silent",
            "--show-error",
            "--globoff",
            "--location",
            "--proto",
            if local { "=http" } else { "=https" },
            "--proto-redir",
            "=https",
            "--max-time",
            "120",
            "--max-filesize",
            &limit.to_string(),
            "--",
            url,
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()?;
    let mut out = Vec::new();
    let read = child
        .stdout
        .take()
        .unwrap()
        .take(limit as u64 + 1)
        .read_to_end(&mut out);
    let status = child.wait()?;
    read?;
    if !status.success() {
        return Err(format!("release download failed: {status}").into());
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pinned_sources_never_resolve_latest() {
        let io = Io {
            env: &|_| None,
            stdout: &mut std::io::sink(),
            stderr: &mut std::io::sink(),
            cwd: Default::default(),
            now: 0.,
            origin: std::time::Instant::now(),
        };
        let own = format!("squeal--v{OWN}");
        for (args, tag) in [
            // A stable release once named the beta that its line began with.
            (vec!["--prerelease"], own.as_str()),
            (vec!["--version", "0.1.811"], "squeal--v0.1.811"),
            (
                vec!["--version", "squeal--v0.2.0-rc.3", "--prerelease"],
                "squeal--v0.2.0-rc.3",
            ),
        ] {
            let options =
                Options::parse(&args.into_iter().map(String::from).collect::<Vec<_>>()).unwrap();
            let source = Source::new(&options, &io).unwrap();
            assert_eq!(
                source.base,
                format!("https://github.com/hearsay-tools/squeal/releases/download/{tag}")
            );
        }
    }

    #[test]
    fn tags_are_not_paths_or_channel_names() {
        for version in [
            "../escape",
            "latest",
            "0.2.0/other",
            "0.2.0?",
            "squeal--v",
            "squeal--v0.2.0-",
            "--yes",
        ] {
            assert!(Options::parse(&["--version".into(), version.into()]).is_none());
        }
    }
}
