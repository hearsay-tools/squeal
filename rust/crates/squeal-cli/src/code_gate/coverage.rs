//! Map runner payloads through the shipping coverage worker. Only a payload inside this
//! host's private temp directory is admitted. Missing or malformed records never imply zero hits.
use super::{bounded, list, runner::Runner, text};
use base64::{Engine, engine::general_purpose::STANDARD};
use squeal_ci::endpoints::object_format;
use squeal_code_pass::store::{CoverageRecord, CoverageSource};
use squeal_json::{Value, object, parse, to_string};
use squeal_keys::files::ObjectFormat;
use squeal_store::{decode::inflate_raw, repos::TestFileRef};
use std::{
    fs,
    io::{Read, Seek, Write},
    path::Path,
    process::Command,
};

fn decode_source(s: &Value) -> Option<CoverageSource> {
    let mut functions = vec![];
    for f in s["functions"].as_array()? {
        let data: [i64; 5] = f
            .as_array()?
            .iter()
            .map(Value::as_i64)
            .collect::<Option<Vec<_>>>()?
            .try_into()
            .ok()?;
        if data.iter().any(|&v| v < 0) || data[4] > 1 {
            return None;
        }
        functions.push(data);
    }
    Some(CoverageSource {
        path: s["path"].as_str()?.into(),
        blob: s["blob"].as_str()?.into(),
        lines: STANDARD.decode(s["lines"].as_str()?).ok()?,
        covered: STANDARD.decode(s["covered"].as_str()?).ok()?,
        functions,
    })
}
pub fn part_record(part: &Value, file: &Value) -> Option<CoverageRecord> {
    let table = &part["coverage"];
    let entry = &table["records"][file["record"].as_i64()? as usize];
    let sources = entry["sources"]
        .as_array()?
        .iter()
        .map(|n| decode_source(&table["sources"][n.as_i64()? as usize]))
        .collect::<Option<_>>()?;
    let unread = entry["unread"]
        .as_array()?
        .iter()
        .map(|s| Some(s.as_str()?.to_owned()))
        .collect::<Option<_>>()?;
    Some(CoverageRecord { sources, unread })
}
fn piece(bytes: &[u8], path: &str) -> Option<CoverageSource> {
    let json = inflate_raw(bytes).ok()?;
    let source = decode_source(&parse(std::str::from_utf8(&json).ok()?).ok()?)?;
    (source.path == path).then_some(source)
}
pub fn stored(
    s: &squeal_store::Snapshot<'_>,
    key: &str,
) -> Result<Option<CoverageRecord>, squeal_store::StoreError> {
    use rusqlite::OptionalExtension;
    let row: Option<Vec<u8>> = s
        .connection()
        .query_row(
            "SELECT record FROM coverage WHERE result_key=? AND provider_version=?",
            (key, squeal_code_pass::store::COVERAGE_RECORD_VERSION),
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| s.error(e))?;
    let Some(bytes) = row else { return Ok(None) };
    let Some(v) = inflate_raw(&bytes)
        .ok()
        .and_then(|b| parse(std::str::from_utf8(&b).ok()?).ok())
    else {
        return Ok(None);
    };
    let Some(pairs) = v["parts"].as_array() else {
        return Ok(CoverageRecord::decode(&bytes));
    };
    // Manifest deltas address never-reused part IDs within this snapshot.
    let mut record = CoverageRecord::default();
    let (mut at, mut id) = (0i64, 0i64);
    if v["v"] != 1 || pairs.len() % 2 != 0 || v["unreadAt"].as_array().is_none() {
        return Ok(None);
    }
    for pair in pairs.as_chunks::<2>().0 {
        let (Some(a), Some(b)) = (
            pair[0].as_i64().and_then(|x| at.checked_add(x)),
            pair[1].as_i64().and_then(|x| id.checked_add(x)),
        ) else {
            return Ok(None);
        };
        (at, id) = (a, b);
        let part: Option<Vec<u8>> = s
            .connection()
            .query_row("SELECT part FROM coverage_parts WHERE id=?", [id], |r| {
                r.get(0)
            })
            .optional()
            .map_err(|e| s.error(e))?;
        let Some(source) = part.and_then(|b| piece(&b, v["unread"][at as usize].as_str()?)) else {
            return Ok(None);
        };
        record.sources.push(source);
    }
    for p in list(&v["unreadAt"]) {
        let Some(path) = p.as_i64().and_then(|i| v["unread"][i as usize].as_str()) else {
            return Ok(None);
        };
        record.unread.push(path.into())
    }
    Ok(Some(record))
}
fn mapped(v: &Value) -> Option<CoverageRecord> {
    let mut record = CoverageRecord::default();
    let path = |i: &Value| v["paths"][i.as_i64()? as usize].as_str();
    for part in v["parts"].as_array()? {
        let hex = part["bytes"].as_str()?;
        if !hex.is_ascii() || hex.len() % 2 != 0 {
            return None;
        }
        let bytes = (0..hex.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&hex[i..i + 2], 16))
            .collect::<Result<Vec<_>, _>>()
            .ok()?;
        record.sources.push(piece(&bytes, path(&part["at"])?)?);
    }
    for i in v["unread"].as_array()? {
        record.unread.push(path(i)?.into())
    }
    Some(record)
}
pub fn map(r: &Runner, file: &TestFileRef, wire: Value) -> Option<CoverageRecord> {
    let (index, f) = list(&wire["files"])
        .iter()
        .enumerate()
        .find(|(_, f)| TestFileRef::from_json(&f["testFile"]).as_ref() == Some(file))?;
    let payload = Path::new(f["payload"].as_str()?);
    if !payload
        .canonicalize()
        .ok()?
        .starts_with(r.temp.path().canonicalize().ok()?)
        || !fs::symlink_metadata(payload).ok()?.is_file()
    {
        return None;
    }
    let stage = tempfile::tempdir().ok()?;
    let target = stage.path().join("payload.json");
    fs::rename(payload, &target).ok()?;
    if !fs::symlink_metadata(&target).ok()?.is_file() {
        return None;
    }
    let mut job = object! {"testFile"=>file.json(),"payload"=>target.to_str()?};
    if r.name == "node-test" {
        super::set(&mut job, "ownRoot", r.root.to_str()?);
    }
    if let Some(children) = f.get("children") {
        let dir = Path::new(children["dir"].as_str()?);
        if dir.exists() {
            if dir.parent() != payload.parent() || !fs::symlink_metadata(dir).ok()?.is_dir() {
                return None;
            }
            let dest = stage.path().join("children");
            fs::rename(dir, &dest).ok()?;
            if !fs::symlink_metadata(&dest).ok()?.is_dir()
                || fs::read_dir(&dest)
                    .ok()?
                    .any(|p| !p.and_then(|e| e.file_type()).is_ok_and(|t| t.is_file()))
            {
                return None;
            }
            super::set(
                &mut job,
                "children",
                object! {"root"=>r.root.to_str()?,"dir"=>dest.to_str()?},
            );
        }
    }
    let format = match object_format(&r.root).ok()? {
        ObjectFormat::Sha1 => "sha1",
        ObjectFormat::Sha256 => "sha256",
    };
    let request = object! {"excluded"=>Vec::<String>::new(),"format"=>format,"wires"=>vec![wire],"jobs"=>vec![object!{"wire"=>0,"file"=>index as i64,"job"=>job}]};
    let mut input = tempfile::tempfile().ok()?;
    let mut output = tempfile::tempfile().ok()?;
    input.write_all(to_string(&request).as_bytes()).ok()?;
    input.rewind().ok()?;
    // Reuse the protocol bridge; the shipping JS worker does the mapping, not the CLI.
    let mut cmd = Command::new(&r.node);
    cmd.current_dir(&r.root)
        .args([
            "--max-old-space-size=512",
            "-e",
            include_str!("../../../squeal-daemon/src/registration/coverage/map.cjs"),
        ])
        .arg(r.cli.with_file_name("coverage-map.mjs"))
        .arg(r.cli.parent()?.parent()?.join("coverage/provider.mjs"))
        .stdin(input)
        .stdout(output.try_clone().ok()?);
    bounded(&mut cmd, r.end).ok()?;
    output.rewind().ok()?;
    let mut answer = String::new();
    output.take(64 << 20).read_to_string(&mut answer).ok()?;
    let v = parse(&answer).ok()?;
    if !text(&v["error"]).is_empty() {
        eprintln!("squeal code: coverage: {}", text(&v["error"]))
    }
    mapped(&v)
}
