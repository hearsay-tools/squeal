//! Version-four coverage rows. Both whole records and manifests decode to the
//! same v1 payload. Bitsets use zero-based lines, low bit first.
use super::{Store, parts};
use rusqlite::{OptionalExtension, Result, params};
use squeal_json::{Value, object, parse, to_string};
use squeal_keys::digest::base64;
use squeal_store::decode::inflate_raw;

pub const COVERAGE_RECORD_VERSION: i64 = 4;
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CoverageSource {
    pub path: String,
    pub blob: String,
    pub lines: Vec<u8>,
    pub covered: Vec<u8>,
    /// V8 spans: one-based lines, zero-based inclusive columns, hit (0 or 1).
    pub functions: Vec<[i64; 5]>,
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CoverageRecord {
    pub sources: Vec<CoverageSource>,
    pub unread: Vec<String>,
}

fn bits(text: &str) -> Option<Vec<u8>> {
    let (mut value, mut len) = (0u16, 0);
    let mut out = Vec::new();
    for c in text.bytes() {
        let n = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' => break,
            _ => return None,
        };
        value = (value << 6) | u16::from(n);
        len += 6;
        if len >= 8 {
            len -= 8;
            out.push((value >> len) as u8);
        }
    }
    (base64(&out) == text).then_some(out)
}
impl CoverageSource {
    pub(super) fn json(&self) -> Value {
        object! {
            "path" => &self.path,
            "blob" => &self.blob,
            "lines" => base64(&self.lines),
            "covered" => base64(&self.covered),
            "functions" => self.functions.iter().map(|f|f.to_vec()).collect::<Vec<_>>()
        }
    }
    fn decode(v: &Value) -> Option<Self> {
        let functions = v["functions"]
            .as_array()?
            .iter()
            .map(|f| {
                let a: [i64; 5] = f
                    .as_array()?
                    .iter()
                    .map(Value::as_i64)
                    .collect::<Option<Vec<_>>>()?
                    .try_into()
                    .ok()?;
                (matches!(a[4], 0 | 1) && a[..4].iter().all(|&x| x >= 0)).then_some(a)
            })
            .collect::<Option<Vec<_>>>()?;
        Some(Self {
            path: v["path"].as_str()?.into(),
            blob: v["blob"].as_str()?.into(),
            lines: bits(v["lines"].as_str()?)?,
            covered: bits(v["covered"].as_str()?)?,
            functions,
        })
    }
}
/// Stored (uncompressed) DEFLATE blocks also compose with Node's sync-flushed parts.
pub(super) fn stored(text: &str, last: bool) -> Vec<u8> {
    let mut bytes = Vec::new();
    let chunks = text.as_bytes().chunks(65535);
    let total = chunks.len();
    for (i, c) in chunks.enumerate() {
        let n = c.len() as u16;
        bytes.push(u8::from(last && i + 1 == total));
        bytes.extend(n.to_le_bytes());
        bytes.extend((!n).to_le_bytes());
        bytes.extend(c);
    }
    bytes
}
pub(super) fn inflate(bytes: &[u8]) -> Option<Value> {
    // The shared inflater also accepts unfinished streams (for parts). An
    // invalid block after the input must be ignored, not consumed, at EOF.
    let mut input = bytes.to_vec();
    input.extend([255; 8]);
    let decoded = inflate_raw(&input).ok()?;
    parse(std::str::from_utf8(&decoded).ok()?).ok()
}
impl CoverageRecord {
    pub fn encode(&self) -> Vec<u8> {
        let json = object! {
            "v" => 1_i64,
            "sources" => self.sources.iter().map(CoverageSource::json).collect::<Vec<_>>(),
            "unread" => &self.unread
        };
        stored(&to_string(&json), true)
    }
    pub fn decode(bytes: &[u8]) -> Option<Self> {
        let v = inflate(bytes)?;
        if v["v"] != 1 {
            return None;
        }
        Some(Self {
            sources: v["sources"]
                .as_array()?
                .iter()
                .map(CoverageSource::decode)
                .collect::<Option<_>>()?,
            unread: v["unread"]
                .as_array()?
                .iter()
                .map(|p| Some(p.as_str()?.into()))
                .collect::<Option<_>>()?,
        })
    }
}
impl<C: std::ops::Deref<Target = rusqlite::Connection>> Store<C> {
    pub fn stored_at(&self, key: &str, version: i64) -> Result<Option<i64>> {
        self.db
            .query_row(
                "SELECT recorded_at FROM coverage INDEXED BY coverage_stored
            WHERE result_key=? AND provider_version=?",
                params![key, version],
                |r| r.get(0),
            )
            .optional()
    }
    pub fn put_coverage(&self, key: &str, version: i64, record: &[u8], at: i64) -> Result<()> {
        self.db.execute(
            "INSERT INTO coverage(result_key,provider_version,record,recorded_at)
            VALUES (?,?,?,?) ON CONFLICT DO UPDATE SET record=excluded.record,
            recorded_at=max(excluded.recorded_at, recorded_at+1)",
            params![key, version, record, at],
        )?;
        Ok(())
    }
}
impl Store {
    pub fn coverage(&self, key: &str, version: i64) -> Result<Option<Vec<u8>>> {
        let row = self.snapshot(|tx| super::StoreTx::new(tx).record(key, version))?;
        let Some(record) = row.and_then(|(_, bytes)| parts::Record::new(bytes)) else {
            return Ok(None);
        };
        let mut parts = parts::Parts::default();
        self.snapshot(|tx| record.read(&super::StoreTx::new(tx), &mut parts))?;
        Ok(Some(record.assemble(&parts)))
    }
}
impl super::StoreTx<'_> {
    /// A timestamp and its exact bytes (whole record or manifest) from one snapshot.
    pub fn record(&self, key: &str, version: i64) -> Result<Option<(i64, Vec<u8>)>> {
        self.db
            .query_row(
                "SELECT recorded_at,record FROM coverage WHERE result_key=? AND provider_version=?",
                params![key, version],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
    }
}
