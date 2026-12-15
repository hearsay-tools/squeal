//! 026 D9. The host maps V8 data where it ran. The daemon accepts only
//! well-shaped relative records, after the lane has accepted the run proof.
use crate::{
    settings::number,
    tree_wire::{RemoteRecord, TestFileRef, inside_root, unbase64},
};
use miniz_oxide::{
    deflate::{
        compress_to_vec,
        core::{
            CompressorOxide, TDEFLFlush, TDEFLStatus, compress_to_output,
            create_comp_flags_from_zip_params,
        },
    },
    inflate::decompress_to_vec_with_limit,
};
use squeal_json::{JsString, Value, parse, quote_js, to_string};
use squeal_keys::{
    digest::{base64, sha256_hex},
    files::ObjectFormat,
};
use std::{
    collections::{HashMap, HashSet},
    fs, io,
    path::{Path, PathBuf},
};

pub const COVERAGE_RECORD_VERSION: u32 = 4;
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SharedRecord {
    pub paths: Vec<JsString>,
    pub parts: Vec<SharedPart>,
    pub unread: Vec<usize>,
    pub tail: Vec<u8>,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SharedPart {
    pub at: usize,
    pub hash: String,
    pub bytes: Vec<u8>,
}

pub fn records_without(records: &[RemoteRecord], without: &[TestFileRef]) -> Vec<RemoteRecord> {
    let gone: HashSet<_> = without.iter().collect();
    records
        .iter()
        .filter(|r| !gone.contains(&r.test_file))
        .cloned()
        .collect()
}

fn checked_path(v: Option<&Value>) -> Result<&JsString, String> {
    // Only ASCII separators, dots and NUL affect containment. Never use
    // the encoded form to compare paths, order them or construct a part.
    v.and_then(Value::as_js_str)
        .filter(|p| inside_root(p.to_string_lossy().as_bytes()))
        .ok_or_else(|| {
            format!(
                "its remote record names a path outside the root: {}",
                v.map_or_else(|| "undefined".into(), to_string)
            )
        })
}
fn shaped(source: &Value) -> bool {
    ["blob", "lines", "covered"]
        .iter()
        .all(|&key| source[key].as_js_str().is_some())
        && source["functions"].as_array().is_some_and(|spans| {
            spans.iter().all(|span| {
                span.as_array().is_some_and(|values| {
                    values.len() == 5
                        && values.iter().all(|v| number(v).is_some_and(f64::is_finite))
                })
            })
        })
}

/// A broken remote record cannot reject the test result that carried it.
pub fn shared_of(remote: &RemoteRecord) -> Result<SharedRecord, String> {
    // The UTF-8 bytes must fit a V8 string after decoding (at most three
    // bytes per UTF-16 code unit). Never take an output size from the wire.
    let bytes = decompress_to_vec_with_limit(&unbase64(&remote.record), 3 * 0x1fffffe8)
        .map_err(|e| format!("its remote record does not decode: {e}"))?;
    let record = parse(&String::from_utf8_lossy(&bytes))
        .map_err(|e| format!("its remote record does not decode: {e}"))?;
    let invalid = "its remote record is not a coverage record";
    if number(&record["v"]) != Some(1.) {
        return Err(invalid.into());
    }
    let sources = record["sources"].as_array().ok_or(invalid)?;
    let unread = record["unread"].as_array().ok_or(invalid)?;
    let mut paths = vec![];
    for source in sources {
        if source.as_object().is_none() {
            return Err(format!(
                "its remote record has a source that is not an object: {}",
                to_string(source)
            ));
        }
        let p = checked_path(source.get("path"))?;
        if !shaped(source) {
            return Err(format!(
                "its remote record has a malformed source: {}",
                quote_js(p)
            ));
        }
        paths.push(p.clone());
    }
    for path in unread {
        paths.push(checked_path(Some(path))?.clone())
    }
    paths.sort();
    paths.dedup();
    let index = |v: &Value| paths.binary_search(v.as_js_str().unwrap()).unwrap();
    let mut unread: Vec<_> = unread.iter().map(index).collect();
    unread.sort_unstable();
    unread.dedup();
    let parts = sources
        .iter()
        .map(|s| part(s, index(&s["path"])))
        .collect::<Result<_, _>>()?;
    let tail = compress_to_vec(
        format!("\"unread\":{}}}", to_string(&Value::from(&paths))).as_bytes(),
        6,
    );
    Ok(SharedRecord {
        paths,
        parts,
        unread,
        tail,
    })
}

fn stored(out: &mut Vec<u8>, bytes: &[u8]) {
    for chunk in bytes.chunks(65535) {
        let len = chunk.len() as u16;
        out.push(0);
        out.extend(len.to_le_bytes());
        out.extend((!len).to_le_bytes());
        out.extend(chunk);
    }
}
fn part(source: &Value, at: usize) -> Result<SharedPart, String> {
    // D3: the field order enters the hash, independently of incoming order.
    let head = format!("{{\"path\":{},", to_string(&source["path"]));
    let rest = format!(
        "\"blob\":{},\"lines\":{},\"covered\":{},\"functions\":{}}}",
        to_string(&source["blob"]),
        to_string(&source["lines"]),
        to_string(&source["covered"]),
        to_string(&source["functions"])
    );
    let hash = sha256_hex(&[
        format!("{COVERAGE_RECORD_VERSION}\n").as_bytes(),
        head.as_bytes(),
        rest.as_bytes(),
    ]);
    let mut bytes = vec![];
    stored(&mut bytes, head.as_bytes());
    if head.encode_utf16().count() + rest.encode_utf16().count() > 1024 {
        let mut compressor = CompressorOxide::new(create_comp_flags_from_zip_params(6, 0, 0));
        let (status, n) = compress_to_output(
            &mut compressor,
            rest.as_bytes(),
            TDEFLFlush::Sync,
            |chunk| {
                bytes.extend(chunk);
                true
            },
        );
        if status != TDEFLStatus::Okay || n != rest.len() {
            return Err("its remote record is not shared: could not deflate source".into());
        }
    } else {
        stored(&mut bytes, rest.as_bytes())
    }
    Ok(SharedPart { at, hash, bytes })
}

/// Host-only payloads. The adapter supplies the `mapHere` operation, including
/// provider exclusion and source-map state, not a path on the daemon machine.
pub struct CoveredFile<T> {
    pub test_file: TestFileRef,
    pub payload: PathBuf,
    pub children: Option<PathBuf>,
    pub sources: T,
}
pub struct RemoteCoverage<T> {
    temp_dir: PathBuf,
    runs: HashMap<JsString, Vec<CoveredFile<T>>>,
}
impl<T> RemoteCoverage<T> {
    pub fn new(temp_dir: &Path) -> Self {
        Self {
            temp_dir: temp_dir.into(),
            runs: HashMap::new(),
        }
    }
    pub fn collected(&mut self, run_id: JsString, files: Vec<CoveredFile<T>>) {
        self.runs.entry(run_id).or_default().extend(files)
    }
    pub fn take(
        &mut self,
        run_id: &JsString,
        format: ObjectFormat,
        mut map: impl FnMut(
            &CoveredFile<T>,
            ObjectFormat,
            &mut dyn FnMut(&str),
        ) -> Result<Vec<u8>, String>,
        mut log: impl FnMut(String),
    ) -> Vec<RemoteRecord> {
        let mut records = vec![];
        for file in self.runs.remove(run_id).unwrap_or_default() {
            let path = &file.test_file.path;
            let result = map(&file, format, &mut |why| {
                log(format!(
                    "coverage: {path}: a child process's file was dropped: {why}"
                ))
            });
            if let Err(e) = self.cleanup(&file) {
                log(format!("coverage: {path}: could not remove payload: {e}"))
            }
            match result {
                Ok(bytes) => records.push(RemoteRecord {
                    test_file: file.test_file,
                    record: base64(&bytes).into(),
                }),
                Err(why) => log(format!("coverage: {path}: not mapped: {why}")),
            }
        }
        records
    }
    pub fn drop_run(&mut self, run_id: &JsString) -> io::Result<()> {
        let mut result = Ok(());
        for file in self.runs.remove(run_id).unwrap_or_default() {
            result = result.and(self.cleanup(&file))
        }
        result
    }
    fn cleanup(&self, file: &CoveredFile<T>) -> io::Result<()> {
        let remove = |p: &Path, dir: bool| {
            let Some(parent) = p.parent() else {
                return Err(io::Error::other("missing coverage parent"));
            };
            if p.file_name().is_none()
                || !parent
                    .canonicalize()?
                    .starts_with(self.temp_dir.canonicalize()?)
            {
                return Err(io::Error::other("coverage payload outside temp directory"));
            }
            let result = if dir {
                fs::remove_dir_all(p)
            } else {
                fs::remove_file(p)
            };
            match result {
                Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
                r => r,
            }
        };
        let payload = remove(&file.payload, false);
        payload.and(file.children.as_deref().map_or(Ok(()), |p| remove(p, true)))
    }
}
