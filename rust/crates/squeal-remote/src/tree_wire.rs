//! Spec 021 D10: file manifests and compressed tree writes.
mod codec;
pub(crate) use codec::unbase64;
mod messages;
pub use messages::*;
use squeal_json::{JsString, MAX_SAFE_INTEGER, Object, Value, number, object, quote_js};
use squeal_keys::{
    digest::base64,
    files::{ObjectFormat, blob_hash},
};
pub use squeal_wire::tree::TreeMode;

pub const HOST_PROVIDER: &str = "squeal:host-provider";
pub const LOG_BYTES: usize = 2 * 1024 * 1024;

/// The transfer always uses SHA-1, even for a SHA-256 repository. Coverage
/// separately uses `blob_hash` with the repository's own format.
pub fn tree_blob(bytes: &[u8]) -> String {
    blob_hash(bytes, ObjectFormat::Sha1)
}

pub fn inside_root(path: impl AsRef<[u8]>) -> bool {
    let path = path.as_ref();
    !path.contains(&0)
        && path != b".git"
        && !path.starts_with(b".git/")
        && path
            .split(|&c| c == b'/')
            .all(|part| !matches!(part, b"" | b"." | b".."))
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TreeEntry {
    pub path: JsString,
    pub blob: JsString,
    pub mode: TreeMode,
}

impl From<squeal_wire::tree::TreeEntry> for TreeEntry {
    fn from(entry: squeal_wire::tree::TreeEntry) -> Self {
        Self {
            path: entry.path.into(),
            blob: entry.blob.into(),
            mode: entry.mode,
        }
    }
}

fn text(value: &Value, key: &str) -> Result<JsString, String> {
    value[key]
        .as_js_str()
        .cloned()
        .ok_or_else(|| format!("runner host: expected string {key}"))
}

impl TreeEntry {
    pub fn from_json(v: &Value) -> Result<Self, String> {
        let mode = match v.get("mode") {
            None => TreeMode::Plain,
            Some(m) if m == &"x" => TreeMode::Executable,
            Some(m) if m == &"link" => TreeMode::Link,
            _ => return Err("runner host: invalid tree entry mode".into()),
        };
        Ok(Self {
            path: text(v, "path")?,
            blob: text(v, "blob")?,
            mode,
        })
    }
    fn fields(&self) -> Object {
        let mut o = Object::new();
        o.insert("path", &self.path);
        o.insert("blob", &self.blob);
        match self.mode {
            TreeMode::Plain => (),
            TreeMode::Executable => o.insert("mode", "x"),
            TreeMode::Link => o.insert("mode", "link"),
        }
        o
    }
    pub fn json(&self) -> Value {
        self.fields().into()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct WireFile {
    pub entry: TreeEntry,
    pub size: f64,
}

impl WireFile {
    pub fn json(&self) -> Value {
        let mut o = self.entry.fields();
        o.insert("size", self.size);
        o.into()
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct TreeWrite {
    pub files: Vec<WireFile>,
    pub gzip: JsString,
    pub removed: Vec<JsString>,
}

impl TreeWrite {
    pub fn json(&self) -> Value {
        object! {"files"=>self.files.iter().map(WireFile::json).collect::<Vec<_>>(), "gzip"=>&self.gzip, "removed"=>&self.removed}
    }
    pub fn from_json(v: &Value) -> Result<Self, String> {
        let mut files = vec![];
        for file in v["files"].as_array().ok_or("runner host: expected files")? {
            let entry = TreeEntry::from_json(file)?;
            let size = crate::settings::number(&file["size"]).ok_or_else(|| {
                format!(
                    "runner host: the size of {} is no byte count: {}",
                    quote_js(&entry.path),
                    squeal_json::to_string(&file["size"])
                )
            })?;
            files.push(WireFile { entry, size });
        }
        let removed = v["removed"]
            .as_array()
            .ok_or("runner host: expected removed")?
            .iter()
            .map(|p| {
                p.as_js_str()
                    .cloned()
                    .ok_or("runner host: expected a removed path")
            })
            .collect::<Result<_, _>>()?;
        Ok(Self {
            files,
            gzip: text(v, "gzip")?,
            removed,
        })
    }
}

pub fn pack_files(read: &[(TreeEntry, Vec<u8>)]) -> TreeWrite {
    if read.is_empty() {
        return TreeWrite::default();
    }
    let mut all = Vec::new();
    let files = read
        .iter()
        .map(|(entry, bytes)| {
            all.extend_from_slice(bytes);
            WireFile {
                entry: entry.clone(),
                size: bytes.len() as f64,
            }
        })
        .collect();
    TreeWrite {
        files,
        gzip: base64(&codec::gzip(&all)).into(),
        removed: vec![],
    }
}

/// Validate all sizes before decompression; never allocate using a remote
/// claim alone. A malformed write produces no partial list of files.
pub fn unpack_files(write: &TreeWrite) -> Result<Vec<(&WireFile, Vec<u8>)>, String> {
    let mut total = 0.;
    for file in &write.files {
        if !(0.0..=MAX_SAFE_INTEGER as f64).contains(&file.size) || file.size.fract() != 0. {
            return Err(format!(
                "runner host: the size of {} is no byte count: {}",
                quote_js(&file.entry.path),
                number(file.size)
            ));
        }
        total += file.size;
    }
    if total > MAX_SAFE_INTEGER as f64 {
        return Err(format!(
            "runner host: a write's sizes add up past a byte count: {}",
            number(total)
        ));
    }
    if write.files.is_empty() {
        if !write.gzip.is_empty() {
            return Err("runner host: a write without files carries bytes".into());
        }
        return Ok(vec![]);
    }
    let total = total as usize;
    let all = codec::gunzip(&unbase64(&write.gzip), total.max(1))
        .map_err(|why| format!("runner host: a write's bytes do not unpack: {why}"))?;
    if all.len() != total {
        return Err(format!(
            "runner host: a write holds {} bytes, its files {total}",
            all.len()
        ));
    }
    let mut rest = all.as_slice();
    Ok(write
        .files
        .iter()
        .map(|file| {
            let (bytes, next) = rest.split_at(file.size as usize);
            rest = next;
            (file, bytes.to_owned())
        })
        .collect())
}
