use super::*;
use squeal_json::{parse, to_string};
use squeal_remote::{
    coverage::{SharedPart, SharedRecord},
    tree_wire::inside_root,
};
use std::{
    io::{Read, Seek, Write},
    process::{Child, Stdio},
    time::{Duration, Instant},
};

struct Process(Child);
impl Drop for Process {
    fn drop(&mut self) {
        let _ = self.0.kill();
        if let Err(e) = self.0.wait() {
            eprintln!("coverage helper teardown: {e}");
        }
    }
}

fn decode(value: &Value) -> Option<SharedRecord> {
    let bytes = |x: &Value| {
        let s = x.as_str()?;
        if !s.is_ascii() || !s.len().is_multiple_of(2) {
            return None;
        }
        (0..s.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&s[i..i + 2], 16).ok())
            .collect::<Option<Vec<_>>>()
    };
    let paths = value["paths"]
        .as_array()?
        .iter()
        .map(|p| inside_root(p.as_str()?).then(|| p.as_js_str().unwrap().clone()))
        .collect::<Option<Vec<_>>>()?;
    let index = |x: &Value| {
        usize::try_from(x.as_i64()?)
            .ok()
            .filter(|n| *n < paths.len())
    };
    let parts = value["parts"]
        .as_array()?
        .iter()
        .map(|p| {
            let hash = p["hash"].as_str()?;
            if hash.len() != 64 || !hash.bytes().all(|c| c.is_ascii_hexdigit()) {
                return None;
            }
            Some(SharedPart {
                at: index(&p["at"])?,
                hash: hash.to_owned(),
                bytes: bytes(&p["bytes"])?,
            })
        })
        .collect::<Option<Vec<_>>>()?;
    let unread = value["unread"]
        .as_array()?
        .iter()
        .map(index)
        .collect::<Option<Vec<_>>>()?;
    Some(SharedRecord {
        paths,
        parts,
        unread,
        tail: bytes(&value["tail"])?,
    })
}

impl Batch {
    pub fn map(
        self,
        stop: &AtomicBool,
        bundle: &Path,
        pid: &std::sync::atomic::AtomicU32,
    ) -> io::Result<(Records, u64)> {
        let mapper = bundle.canonicalize()?.with_file_name("coverage-map.mjs");
        bundle_file(&mapper)?;
        let node = self
            .env
            .session_node()
            .ok_or_else(|| io::Error::other("no pinned mapper Node"))?;
        let format = match self.format {
            ObjectFormat::Sha1 => "sha1",
            ObjectFormat::Sha256 => "sha256",
        };
        let skip = squeal_policy::InputMatcher::new(
            self.exclude
                .as_array()
                .unwrap()
                .iter()
                .filter_map(Value::as_js_str),
        )
        .map_err(|e| io::Error::other(e.to_string_lossy()))?;
        let excluded = self
            .wires
            .iter()
            .filter_map(|w| w["sources"].as_array())
            .flatten()
            .filter_map(|s| s["path"].as_str())
            .filter(|p| !inside_root(p) || skip.matches(p))
            .map(Value::from)
            .collect();
        // Use anonymous files: no blocking pipe I/O while timing out or stopping.
        let mut input = self.stage.file("input")?;
        let mut output = self.stage.file("output")?;
        let request = object! {"excluded"=>Value::Array(excluded),"format"=>format,"wires"=>Value::Array(self.wires),"jobs"=>Value::Array(self.jobs)};
        input.write_all(to_string(&request).as_bytes())?;
        input.rewind()?;
        let mut command = self.env.command(node)?;
        command
            .args(["--max-old-space-size=512", "-e", include_str!("map.cjs")])
            .arg(mapper)
            .arg(provider(bundle).ok_or_else(|| io::Error::other("missing provider"))?)
            .stdin(input)
            .stdout(output.try_clone()?)
            .stderr(Stdio::null());
        struct Clear<'a>(&'a std::sync::atomic::AtomicU32);
        impl Drop for Clear<'_> {
            fn drop(&mut self) {
                self.0.store(0, Ordering::Release);
            }
        }
        let mut child = Process(command.spawn()?);
        pid.store(child.0.id(), Ordering::Release);
        let clear = Clear(pid);
        let end = Instant::now() + Duration::from_secs(30);
        loop {
            if stop.load(Ordering::Acquire) || Instant::now() >= end {
                return Err(io::Error::other("coverage helper stopped or timed out"));
            }
            if output.metadata()?.len() > 64 << 20 {
                return Err(io::Error::other("coverage output too large"));
            }
            if let Some(status) = child.0.try_wait()? {
                if !status.success() {
                    return Err(io::Error::other(format!("coverage helper: {status}")));
                }
                break;
            }
            thread::sleep(Duration::from_millis(10));
        }
        drop(clear);
        let mut text = String::new();
        output.rewind()?;
        output.take(64 << 20).read_to_string(&mut text)?;
        let mut records = vec![];
        let mut dropped = 0;
        let mut lines = text.lines();
        for (i, key) in self.keys.into_iter().enumerate() {
            let answer = lines
                .next()
                .and_then(|line| parse(line).ok())
                .filter(|v| v["id"] == i as i64)
                .ok_or_else(|| io::Error::other("missing or misordered coverage reply"))?;
            if let Some(record) = decode(&answer) {
                records.push((key, Arc::new(record)));
                dropped += answer["dropped"].as_i64().unwrap_or_default() as u64;
            } else {
                eprintln!(
                    "coverage job {i}: {}",
                    answer["error"].as_str().unwrap_or("invalid record")
                );
                dropped += 1;
            }
        }
        Ok((records, dropped))
    }
}
