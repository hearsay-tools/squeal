//! Squeal's worker writes byte-aligned raw deflate pieces. Verify the
//! stored path head before inflating a piece, then deduplicate by content.
use super::*;

pub(super) fn header(root: &Path, raw: &Value) -> Value {
    let mut out = if let Some(off) = raw.get("off") {
        object! {"off"=>off.clone()}
    } else {
        let mut v = object! {"provider"=>"squeal","collector"=>raw["collector"].as_str().unwrap_or("squeal")};
        if let Some(version) = raw.get("collectorVersion") {
            set(
                &mut v,
                "collectorVersion",
                version
                    .as_str()
                    .map(str::to_owned)
                    .unwrap_or_else(|| to_string(version)),
            );
        }
        set(&mut v, "providerVersion", 3);
        set(&mut v, "recordVersion", 4);
        v
    };
    if let Some(note) = raw["note"].as_str() {
        set(&mut out, "note", relative_text(root, note));
    }
    if let Some(i) = raw.get("inspector") {
        let refs = |kind: &str| {
            let mut list=items(&i[kind]).iter().filter_map(|v|Some(object!{"project"=>v["project"].clone(),"path"=>relative(root,v["path"].as_str()?)?})).collect::<Vec<_>>();
            list.sort_by(by_ref);
            list
        };
        set(
            &mut out,
            "inspector",
            object! {"loaded"=>refs("loaded"),"unknown"=>refs("unknown")},
        );
    }
    out
}
fn unbase64(s: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(s.len() / 4 * 3);
    let mut acc = 0u32;
    let mut bits = 0;
    for c in s.bytes() {
        let value = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            b'=' => break,
            _ => continue,
        };
        acc = (acc << 6) | u32::from(value);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    out
}
fn matches_head(data: &[u8], path: &str) -> bool {
    if data.len() < 5 || data[0] != 0 {
        return false;
    }
    let n = u16::from_le_bytes([data[1], data[2]]);
    let end = 5 + usize::from(n);
    !n == u16::from_le_bytes([data[3], data[4]])
        && end < data.len()
        && data[5..end] == *format!("{{\"path\":{},", squeal_json::quote(path)).as_bytes()
}
fn decode(raw: &Value) -> Option<(Vec<Value>, Vec<String>)> {
    let paths = raw["paths"].as_array()?;
    let path = |i: &Value| {
        i.as_i64()
            .and_then(|i| paths.get(i as usize))
            .and_then(Value::as_str)
            .unwrap_or_default()
    };
    let mut unread = raw["unread"]
        .as_array()?
        .iter()
        .map(path)
        .collect::<Vec<_>>();
    let mut sources = vec![];
    for part in raw["parts"].as_array()? {
        let path = path(&part["at"]);
        let mut data = unbase64(part["bytes"].as_str()?);
        if !matches_head(&data, path) {
            unread.push(path);
            continue;
        }
        // A final empty stored block ends the non-final, sync-flushed piece.
        data.extend([1, 0, 0, 255, 255]);
        let inflated =
            miniz_oxide::inflate::decompress_to_vec_with_limit(&data, 64 * 1024 * 1024).ok()?;
        let source = parse(std::str::from_utf8(&inflated).ok()?).ok()?;
        if source["path"] != path {
            return None;
        }
        sources.push(source);
    }
    Some((sources, sorted_unique(unread)))
}
#[derive(Default)]
pub(super) struct Table {
    sources: Vec<Value>,
    index: HashMap<String, i64>,
    records: Vec<Value>,
}
impl Table {
    pub(super) fn file(&mut self, file: &mut Value, raw: &Value) {
        if let Some(none) = raw.get("none") {
            set(file, "noRecord", none.clone());
            return;
        }
        let Some((sources, unread)) = decode(&raw["record"]) else {
            set(file, "noRecord", "unmapped");
            return;
        };
        let ids = sources
            .into_iter()
            .map(|source| {
                *self.index.entry(to_string(&source)).or_insert_with(|| {
                    self.sources.push(source);
                    self.sources.len() as i64 - 1
                })
            })
            .collect::<Vec<_>>();
        set(file, "record", self.records.len() as i64);
        self.records.push(object! {"sources"=>ids,"unread"=>unread});
    }
    pub(super) fn records(self) -> Option<Value> {
        (!self.records.is_empty())
            .then(|| object! {"sources"=>self.sources,"records"=>self.records})
    }
}
