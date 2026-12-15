//! Repository paths follow Node's realpathSync, falling back to path.resolve on failure.
use squeal_json::JsString;
use std::{fs, path::Path};

const SLASH: u16 = b'/' as u16;
const DOT: u16 = b'.' as u16;

// Collapse dots before any link lookup, including in a relative link target.
fn resolve(units: &[u16]) -> Vec<u16> {
    let mut parts = Vec::new();
    for part in units.split(|&u| u == SLASH) {
        match part {
            [] | [DOT] => (),
            [DOT, DOT] => parts.truncate(parts.len().saturating_sub(1)),
            _ => parts.push(part),
        }
    }
    let mut resolved = vec![SLASH];
    resolved.extend(parts.join(&SLASH));
    resolved
}

// An OS path can only hold the replacement character, not a lone surrogate. Like
// Node, use it for probes but replace only linked components in the JS string.
fn follow_links(mut path: Vec<u16>) -> Option<JsString> {
    let mut start = 1;
    let mut links = 0;
    while start < path.len() {
        let end = path[start..]
            .iter()
            .position(|&u| u == SLASH)
            .map_or(path.len(), |i| start + i);
        let probe = String::from_utf16_lossy(&path[..end]);
        if !fs::symlink_metadata(&probe).ok()?.is_symlink() {
            start = end + 1;
            continue;
        }
        links += 1;
        if links > 40 {
            return None;
        }
        fs::metadata(&probe).ok()?; // Broken links fall back to the original lexical path.
        let target = fs::read_link(probe).ok()?;
        let mut next = if target.is_absolute() {
            vec![]
        } else {
            path[..start].to_vec()
        };
        next.extend(target.to_string_lossy().encode_utf16());
        next.extend_from_slice(&path[end..]);
        path = resolve(&next);
        start = 1;
    }
    Some(JsString::from_utf16(path))
}

pub(super) fn repository_key(key: &JsString) -> JsString {
    if key.units().next() != Some(SLASH) {
        return key.clone(); // Opaque Git URL.
    }
    let path = resolve(&key.units().collect::<Vec<_>>());
    if let Ok(s) = String::from_utf16(&path) {
        return fs::canonicalize(&s)
            .map_or_else(|_| s.into(), |p| p.to_string_lossy().as_ref().into());
    }
    follow_links(path.clone()).unwrap_or_else(|| JsString::from_utf16(path))
}

/// The caller supplies an absolute repository root.
pub fn normalize(path: &Path) -> String {
    repository_key(&path.to_string_lossy().as_ref().into()).to_string()
}
