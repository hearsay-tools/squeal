//! Node's `path` (POSIX) over text, as the model joins and splits the paths it reads: `join`
//! normalizes (`.` and `..` resolved, repeated `/` folded), as `path.join` does.

/// `path.normalize`.
pub fn normalize(path: &str) -> String {
    if path.is_empty() {
        return ".".to_owned();
    }
    let absolute = path.starts_with('/');
    let trailing = path.ends_with('/');
    let mut parts: Vec<&str> = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                if parts.last().is_some_and(|p| *p != "..") {
                    parts.pop();
                } else if !absolute {
                    parts.push("..");
                }
            }
            other => parts.push(other),
        }
    }
    let mut out = parts.join("/");
    if out.is_empty() && !absolute {
        out.push('.');
    }
    if trailing && !out.is_empty() {
        out.push('/');
    }
    if absolute { format!("/{out}") } else { out }
}

/// `path.join(...parts)`: the non-empty parts joined with `/`, normalized; `.` for none.
pub fn join(parts: &[&str]) -> String {
    let joined: Vec<&str> = parts.iter().copied().filter(|p| !p.is_empty()).collect();
    if joined.is_empty() {
        return ".".to_owned();
    }
    normalize(&joined.join("/"))
}

/// `path.isAbsolute`.
pub fn is_absolute(path: &str) -> bool {
    path.starts_with('/')
}

/// `path.posix.dirname`: up to the last `/` before the last name, as Node cuts it (`/a//b` gives
/// `/a/`, `//a` gives `//`); `.` without one, `/` for the root.
pub fn dirname(path: &str) -> &str {
    let bytes = path.as_bytes();
    if bytes.is_empty() {
        return ".";
    }
    let has_root = bytes[0] == b'/';
    let mut matched_slash = true;
    let mut end = None;
    for i in (1..bytes.len()).rev() {
        if bytes[i] == b'/' {
            if !matched_slash {
                end = Some(i);
                break;
            }
        } else {
            matched_slash = false;
        }
    }
    match end {
        None if has_root => "/",
        None => ".",
        Some(1) if has_root => "//",
        Some(end) => &path[..end],
    }
}

pub use crate::js::basename;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn as_node_path_does() {
        assert_eq!(join(&["/a/b", "../c"]), "/a/c");
        assert_eq!(join(&["/a//b/", "c/"]), "/a/b/c/");
        assert_eq!(join(&["a", ""]), "a");
        assert_eq!(join(&["/", ".."]), "/");
        assert_eq!(join(&["a", "..", ".."]), "..");
        assert_eq!(join(&["", ""]), ".");
        assert_eq!(dirname("/a/b/c"), "/a/b");
        assert_eq!(dirname("/a"), "/");
        assert_eq!(dirname("/"), "/");
        assert_eq!(dirname("a"), ".");
        // Node's own answers (`node -e 'path.posix.dirname(...)'`).
        assert_eq!(dirname("/a//b//"), "/a/");
        assert_eq!(dirname(""), ".");
        assert_eq!(dirname("a/b/"), "a");
        assert_eq!(dirname("//a"), "//");
        assert_eq!(dirname("/a//b"), "/a/");
        assert_eq!(dirname("a//"), ".");
    }
}
