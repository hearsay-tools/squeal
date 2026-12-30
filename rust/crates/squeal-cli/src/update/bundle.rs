//! Schema 1 has a closed inventory. Reconstruct the canonical headers and
//! manifest from the bytes, never extract using names supplied by a tar file.
use super::{Result, release::Source};
use sha2::{Digest, Sha256};
use squeal_json::{Value, object, to_string_pretty};
use std::{fs, os::unix::fs::PermissionsExt, path::Path};
const LIMIT: usize = 256 << 20;
const FILES: &str = include_str!("inventory.txt");
fn mode(path: &str) -> u32 {
    if path == "bin/squeal" { 0o755 } else { 0o644 }
}
pub(super) fn digest(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}
fn header(path: &str, size: usize) -> [u8; 512] {
    let mut h = [0; 512];
    h[..path.len()].copy_from_slice(path.as_bytes());
    h[100..148].copy_from_slice(
        format!(
            "{:07o}\0{:07o}\0{:07o}\0{size:011o}\0{:011o}\0",
            mode(path),
            0,
            0,
            0
        )
        .as_bytes(),
    );
    h[148..156].fill(b' ');
    h[156] = b'0';
    h[257..265].copy_from_slice(b"ustar\x0000");
    let checksum: u32 = h.iter().map(|b| u32::from(*b)).sum();
    h[148..156].copy_from_slice(format!("{checksum:06o}\0 ").as_bytes());
    h
}
fn entry<'a>(tar: &mut &'a [u8], path: &str) -> Result<&'a [u8]> {
    let (h, rest) = tar.split_at_checked(512).ok_or("short tar header")?;
    let size = usize::from_str_radix(std::str::from_utf8(&h[124..135])?, 8)?;
    if size == 0 || size > LIMIT || h != header(path, size) {
        return Err(format!("expected canonical regular file {path}").into());
    }
    let (body, next) = rest
        .split_at_checked(size.next_multiple_of(512))
        .ok_or("short tar entry")?;
    if body[size..].iter().any(|b| *b != 0) {
        return Err("invalid tar padding".into());
    }
    *tar = next;
    Ok(&body[..size])
}

pub(super) struct Bundle {
    pub version: String,
    tar: Vec<u8>,
}
impl Bundle {
    pub fn fetch(source: &Source, desc: &Value) -> Result<Self> {
        let size = desc["size"]
            .as_i64()
            .filter(|n| (1..=LIMIT as i64).contains(n))
            .ok_or("invalid archive size")?;
        let bytes = source.read(&source.asset(), size as usize)?;
        if bytes.len() != size as usize || desc["sha256"] != digest(&bytes).as_str() {
            return Err("archive sha256 or size mismatch".into());
        }
        let tar = squeal_ci::codec::gunzip_limited(&bytes, LIMIT)?;
        let mut rest = tar.as_slice();
        let mut files = vec![];
        let mut manifest = &[][..];
        for path in FILES.split_ascii_whitespace() {
            let body = entry(&mut rest, path)?;
            if path == "bundle.json" {
                manifest = body;
                continue;
            }
            let hash = digest(body);
            if path == "bin/squeal"
                && (desc["binarySize"] != body.len() as i64
                    || desc["binarySha256"] != hash.as_str())
            {
                return Err("binary digest or size mismatch".into());
            }
            files.push(object!{"path"=>path,"sha256"=>hash,"size"=>body.len() as i64,"mode"=>i64::from(mode(path))});
        }
        if rest != [0; 1024] {
            return Err("extra entry or malformed tar ending".into());
        }
        let version = desc["version"].as_str().ok_or("invalid version")?;
        let expected = object! {"schemaVersion"=>1,"version"=>version,"platform"=>source.platform,"target"=>source.target,"commit"=>desc["commit"].clone(),"files"=>files};
        if manifest != format!("{}\n", to_string_pretty(&expected)).as_bytes() {
            return Err("bundle.json metadata or file mismatch".into());
        }
        Ok(Self {
            version: version.into(),
            tar,
        })
    }
    pub fn shims(&self) -> Result<Vec<(&'static str, &[u8])>> {
        let mut rest = self.tar.as_slice();
        let mut shims = vec![];
        for path in FILES.split_ascii_whitespace() {
            let bytes = entry(&mut rest, path)?;
            if path.starts_with("shims/") {
                shims.push((path, bytes));
            }
        }
        Ok(shims)
    }
    pub fn write(&self, dir: &Path) -> Result<()> {
        let mut rest = self.tar.as_slice();
        for path in FILES.split_ascii_whitespace() {
            let file = dir.join(path);
            fs::create_dir_all(file.parent().unwrap())?;
            fs::write(&file, entry(&mut rest, path)?)?;
            fs::set_permissions(file, fs::Permissions::from_mode(mode(path)))?;
        }
        Ok(())
    }
}

impl Bundle {
    // Only execute the fully verified, privately staged tree. Bound both the
    // probe and its stdout, including a pipe inherited by a stuck descendant.
    pub fn check_version(&self, dir: &Path) -> Result<()> {
        use std::{
            io::Read,
            process::{Command, Stdio},
            sync::mpsc,
            thread,
            time::{Duration, Instant},
        };
        let end = Instant::now() + Duration::from_secs(5);
        let mut child = Command::new(dir.join("bin/squeal"))
            .arg("--version")
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .current_dir(dir)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("staged binary --version: {e}"))?;
        let pipe = child.stdout.take().expect("piped stdout");
        let (send, receive) = mpsc::channel();
        thread::spawn(move || {
            let mut out = String::new();
            let read = pipe.take(1025).read_to_string(&mut out);
            let _ = send.send(read.map(|_| out));
        });
        loop {
            match child.try_wait() {
                Ok(Some(status)) if status.success() => break,
                Ok(Some(status)) => {
                    return Err(format!("staged binary --version failed: {status}").into());
                }
                Ok(None) if Instant::now() < end => thread::sleep(Duration::from_millis(5)),
                result => {
                    let _ = child.kill();
                    let _ = child.wait();
                    result?;
                    return Err("staged binary --version timed out".into());
                }
            }
        }
        let out = receive
            .recv_timeout(end.saturating_duration_since(Instant::now()))
            .map_err(|_| "staged binary --version timed out")??;
        if out.len() > 1024 || out.trim() != self.version {
            return Err(format!(
                "staged binary version mismatch: expected {}, got {:?}",
                self.version,
                out.trim()
            )
            .into());
        }
        Ok(())
    }
}

impl Bundle {
    /// A rollback reuses the verifier and the normal staged comparison. The
    /// prior manifest hash was recorded when the active version changed.
    pub fn retained(dir: &Path, version: &str, hash: &str, source: &Source) -> Result<Self> {
        use super::install::Node;
        let mut tar = vec![];
        let mut files = vec![];
        let mut manifest = vec![];
        for path in FILES.split_ascii_whitespace() {
            let file = dir.join(path);
            let Node::File(body, permissions) = Node::read(&file)? else {
                return Err(format!("missing retained file {}", file.display()).into());
            };
            if body.is_empty() || permissions != mode(path) || body.len() + tar.len() > LIMIT {
                return Err(format!("invalid retained file {}", file.display()).into());
            }
            tar.extend(header(path, body.len()));
            tar.extend(&body);
            tar.resize(tar.len().next_multiple_of(512), 0);
            if path == "bundle.json" {
                manifest = body;
            } else {
                files.push(object!{"path"=>path,"sha256"=>digest(&body),"size"=>body.len() as i64,"mode"=>i64::from(permissions)});
            }
        }
        let meta = squeal_json::parse(std::str::from_utf8(&manifest)?)?;
        let expected = object! {"schemaVersion"=>1,"version"=>version,"platform"=>source.platform,"target"=>source.target,"commit"=>meta["commit"].clone(),"files"=>files};
        if digest(&manifest) != hash
            || manifest != format!("{}\n", to_string_pretty(&expected)).as_bytes()
        {
            return Err(format!("retained Squeal {version} changed; not rolling back").into());
        }
        tar.extend([0; 1024]);
        Ok(Self {
            version: version.into(),
            tar,
        })
    }
}
