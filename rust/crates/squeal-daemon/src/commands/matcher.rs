//! Ask only for the primitive lookups made by H, never execute a command or a project script.
use rustix::fs::{OFlags, fcntl_getfl, fcntl_setfl};
use squeal_hooks::before::{self, Command, Listing, Matching};
use squeal_json::{Value, array, parse, to_string};
use squeal_worktree::WorktreeEnv;
use std::{
    cell::RefCell,
    collections::HashMap,
    ffi::OsStr,
    io::{self, Read, Write},
    os::{fd::AsFd, unix::fs::MetadataExt},
    path::PathBuf,
    process::{Child, Stdio},
    time::{Duration, Instant},
};

const LIMIT: usize = 1024 * 1024;
const BUDGET: Duration = Duration::from_secs(2);
const SCRIPT: &str = r#"
const fs = require('node:fs');
const lookups = JSON.parse(fs.readFileSync(0,'utf8'));
const result = lookups.map(([s, path]) => path === undefined
    ? s.toLocaleLowerCase() : new RegExp(s, 'i').test(path));
fs.writeFileSync(1, JSON.stringify([process.release.name, fs.realpathSync(process.execPath),
    process.versions.node, result]));
"#;

#[derive(PartialEq)]
struct Binary {
    path: PathBuf,
    identity: (u64, u64, u64, i64, i64),
}
impl Binary {
    fn read(env: &WorktreeEnv) -> Option<Self> {
        let path = env.session_node()?.canonicalize().ok()?;
        let m = path.metadata().ok()?;
        m.is_file().then_some(Self {
            path,
            identity: (m.dev(), m.ino(), m.size(), m.ctime(), m.ctime_nsec()),
        })
    }
    fn verify<'a>(&self, response: &'a Value) -> Option<&'a [Value]> {
        let [name, exe, version, values] = response.as_array()?.as_slice() else {
            return None;
        };
        let mut parts = version.as_str()?.split('.').map(|s| s.parse::<u32>().ok());
        let pair = (parts.next()??, parts.next()??);
        parts.next()??;
        if pair < (22, 19)
            || parts.next().is_some()
            || name.as_str()? != "node"
            || exe.as_str()? != self.path.to_str()?
        {
            return None;
        }
        Some(values.as_array()?)
    }
}

#[derive(Default)]
pub(super) struct MatchingFacts {
    binary: Option<Binary>,
    lower: HashMap<String, String>,
    patterns: HashMap<String, HashMap<String, bool>>,
}
impl MatchingFacts {
    pub fn current(&self, env: &WorktreeEnv) -> bool {
        self.binary.is_none() || Binary::read(env) == self.binary
    }
}
impl Matching for MatchingFacts {
    fn jest(&self, pattern: &str, absolute: &str) -> Option<bool> {
        self.patterns.get(pattern)?.get(absolute).copied()
    }
    fn lower(&self, text: &str) -> Option<String> {
        self.lower.get(text).cloned()
    }
}

// A dry resolution collects H's exact strings (including normalized filters). Empty
// lowercases hit every file and negative regexes exclude none, so H visits every
// lookup. Discard that selection. Only a second resolution with real facts counts.
#[derive(Default)]
struct Queries(RefCell<(usize, Vec<Value>)>);
impl Queries {
    fn push(&self, text: &str, path: Option<&str>) -> Option<()> {
        let mut queries = self.0.borrow_mut();
        queries.0 += text.len() + path.map_or(0, str::len);
        if queries.0 > LIMIT || queries.1.len() >= 16384 {
            return None;
        }
        queries.1.push(match path {
            Some(p) => array![text, p],
            None => array![text],
        });
        Some(())
    }
}
impl Matching for Queries {
    fn jest(&self, pattern: &str, absolute: &str) -> Option<bool> {
        self.push(pattern, Some(absolute))?;
        Some(false)
    }
    fn lower(&self, text: &str) -> Option<String> {
        self.push(text, None)?;
        Some(String::new())
    }
}

pub(super) fn gather(
    env: &WorktreeEnv,
    command: &Command,
    listing: &Listing<'_>,
    end: Instant,
) -> Option<MatchingFacts> {
    let queries = Queries::default();
    before::resolve(
        command,
        env.root().to_str()?,
        &Listing {
            matching: &queries,
            ..*listing
        },
    )?;
    let mut facts = MatchingFacts::default();
    let (_, entries) = queries.0.into_inner();
    if entries.is_empty() {
        return Some(facts);
    }
    let binary = Binary::read(env)?;
    let request = Value::Array(entries);
    let input = to_string(&request);
    if input.len() > LIMIT || Instant::now() >= end {
        return None;
    }
    // Locale is session-local. In particular NODE_OPTIONS must not load project code.
    let mut cmd = env.command(&binary.path).ok()?;
    cmd.env_clear();
    for key in [
        "LC_ALL",
        "LC_MESSAGES",
        "LANG",
        "HOME",
        "TMPDIR",
        "TEMP",
        "TMP",
    ] {
        if let Some(value) = env.vars().get(OsStr::new(key)) {
            cmd.env(key, value);
        }
    }
    let deadline = end.min(Instant::now() + BUDGET);
    let mut child = cmd
        .args(["--input-type=commonjs", "--eval", SCRIPT])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let output = match exchange(&mut child, input.as_bytes(), deadline) {
        Ok(data) => data,
        Err(_) => {
            // No child code except the fixed synchronous matcher. Never wait beyond budget.
            let _ = child.kill();
            std::thread::Builder::new()
                .spawn(move || child.wait())
                .ok()?;
            return None;
        }
    };
    let values = parse(std::str::from_utf8(&output).ok()?).ok()?;
    let answers = binary.verify(&values)?;
    facts.binary = Some(binary);
    let entries = request.as_array()?;
    if entries.len() != answers.len() {
        return None;
    }
    for (q, v) in entries.iter().zip(answers) {
        let s = q[0].as_str()?.to_owned();
        if let Some(path) = q[1].as_str() {
            facts
                .patterns
                .entry(s)
                .or_default()
                .insert(path.into(), v.as_bool()?);
        } else {
            facts.lower.insert(s, v.as_str()?.into());
        }
    }
    (facts.current(env) && Instant::now() < deadline).then_some(facts)
}

fn nonblocking(fd: impl AsFd) -> io::Result<()> {
    let flags = fcntl_getfl(&fd)?;
    Ok(fcntl_setfl(fd, flags | OFlags::NONBLOCK)?)
}

// The fixed child consumes all stdin before writing. Bound both directions and exit.
fn exchange(child: &mut Child, mut input: &[u8], end: Instant) -> io::Result<Vec<u8>> {
    let mut writer = child.stdin.take().unwrap();
    let mut reader = child.stdout.take().unwrap();
    nonblocking(&writer)?;
    nonblocking(&reader)?;
    let tick = || {
        let left = end
            .checked_duration_since(Instant::now())
            .ok_or(io::ErrorKind::TimedOut)?;
        std::thread::sleep(left.min(Duration::from_millis(1)));
        Ok::<_, io::Error>(())
    };
    while !input.is_empty() {
        match writer.write(input) {
            Ok(0) => return Err(io::ErrorKind::WriteZero.into()),
            Ok(n) => input = &input[n..],
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => tick()?,
            Err(e) => return Err(e),
        }
    }
    drop(writer);
    let mut bytes = Vec::new();
    let mut buf = [0; 8192];
    loop {
        match reader.read(&mut buf) {
            Ok(0) => break,
            Ok(n) if bytes.len() + n <= LIMIT => bytes.extend_from_slice(&buf[..n]),
            Ok(_) => return Err(io::ErrorKind::InvalidData.into()),
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => tick()?,
            Err(e) => return Err(e),
        }
    }
    loop {
        if let Some(status) = child.try_wait()? {
            return Ok(if status.success() { bytes } else { vec![] });
        }
        tick()?;
    }
}
