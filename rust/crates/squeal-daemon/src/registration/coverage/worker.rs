use super::*;
use squeal_json::{parse, to_string};
use squeal_remote::{
    coverage::{SharedPart, SharedRecord},
    tree_wire::inside_root,
};
use std::{
    io::{BufWriter, Read, Seek, Write},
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

/// The jobs of a later batch name their wires behind those of the earlier ones.
fn request(
    out: &mut impl Write,
    (excluded, format): (Value, &str),
    batches: &[(&[Value], &[Value])],
) -> io::Result<()> {
    let excluded = to_string(&excluded);
    write!(
        out,
        r#"{{"excluded":{excluded},"format":"{format}","wires":["#
    )?;
    let mut jobs = vec![];
    let mut count = 0;
    for (wires, own) in batches {
        for job in *own {
            let at = count + job["wire"].as_i64().unwrap();
            jobs.push(object! {"wire"=>at,"file"=>job["file"].clone(),"job"=>job["job"].clone()});
        }
        for wire in *wires {
            let comma = if count > 0 { "," } else { "" };
            write!(out, "{comma}{}", to_string(wire))?;
            count += 1;
        }
    }
    write!(out, r#"],"jobs":{}}}"#, to_string(&Value::Array(jobs)))
}

impl Batch {
    /// One helper for all of them. They join, so what is true of the first is true of each.
    pub fn map(
        batches: &[Self],
        stop: &AtomicBool,
        bundle: &Path,
        pid: &std::sync::atomic::AtomicU32,
    ) -> io::Result<(Timed, u64)> {
        let first = &batches[0];
        let mapper = bundle.canonicalize()?.with_file_name("coverage-map.mjs");
        bundle_file(&mapper)?;
        let node = first
            .env
            .session_node()
            .ok_or_else(|| io::Error::other("no pinned mapper Node"))?;
        let format = match first.format {
            ObjectFormat::Sha1 => "sha1",
            ObjectFormat::Sha256 => "sha256",
        };
        let skip = squeal_policy::InputMatcher::new(
            first
                .exclude
                .as_array()
                .unwrap()
                .iter()
                .filter_map(Value::as_js_str),
        )
        .map_err(|e| io::Error::other(e.to_string_lossy()))?;
        let excluded = batches
            .iter()
            .flat_map(|b| &b.wires)
            .filter_map(|w| w["sources"].as_array())
            .flatten()
            .filter_map(|s| s["path"].as_str())
            .filter(|p| !inside_root(p) || skip.matches(p))
            .map(Value::from)
            .collect();
        // Use anonymous files: no blocking pipe I/O while timing out or stopping.
        let mut input = first.stage.file("input")?;
        let mut output = first.stage.file("output")?;
        let parts: Vec<_> = batches.iter().map(|b| (&*b.wires, &*b.jobs)).collect();
        let mut text = BufWriter::new(&mut input);
        request(&mut text, (Value::Array(excluded), format), &parts)?;
        text.flush()?;
        drop(text);
        input.rewind()?;
        let mut command = first.env.command(node)?;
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
        let mut records: Timed = batches.iter().map(|b| (b.at, vec![])).collect();
        let mut dropped = 0;
        let mut lines = text.lines();
        let keys = batches.iter().enumerate();
        let keys = keys.flat_map(|(b, batch)| batch.keys.iter().map(move |key| (b, key)));
        for (i, (b, key)) in keys.enumerate() {
            let answer = lines
                .next()
                .and_then(|line| parse(line).ok())
                .filter(|v| v["id"] == i as i64)
                .ok_or_else(|| io::Error::other("missing or misordered coverage reply"))?;
            if let Some(record) = decode(&answer) {
                records[b].1.push((key.clone(), Arc::new(record)));
                dropped += answer["dropped"].as_i64().unwrap_or_default() as u64;
            } else {
                eprintln!(
                    "coverage job {i}: {}",
                    answer["error"].as_str().unwrap_or("invalid record")
                );
                dropped += 1;
            }
        }
        records.retain(|(_, records)| !records.is_empty());
        Ok((records, dropped))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One batch is asked for as before. Of two, the later one's wires move.
    #[test]
    fn a_request_names_the_wires_of_each_batch() {
        let wires = |name: &str| vec![object! {"files"=>name}, Value::Null];
        let jobs =
            vec![object! {"wire"=>1i64,"file"=>2i64,"job"=>object!{"testFile"=>"\u{1f600}"}}];
        let ask = |batches: &[(&[Value], &[Value])]| {
            let mut out = vec![];
            let excluded = Value::Array(vec!["x\"y".into()]);
            request(&mut out, (excluded, "sha1"), batches).unwrap();
            String::from_utf8(out).unwrap()
        };
        let (a, b) = (wires("a"), wires("b"));
        let whole = object! {"excluded"=>Value::Array(vec!["x\"y".into()]),"format"=>"sha1",
        "wires"=>Value::Array(a.clone()),"jobs"=>Value::Array(jobs.clone())};
        assert_eq!(ask(&[(&a, &jobs)]), to_string(&whole));
        let two = parse(&ask(&[(&a, &jobs), (&b, &jobs)])).unwrap();
        assert_eq!(two["wires"], Value::Array([a, b].concat()));
        assert_eq!(two["jobs"][0], jobs[0]);
        assert_eq!(two["jobs"][1]["wire"], 3i64);
        assert_eq!(two["jobs"][1]["file"], 2i64);
    }
}
