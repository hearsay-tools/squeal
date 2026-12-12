//! Node's `path.posix` over text, for the crates that join paths as TypeScript does
//! (`squeal-status`'s harness lines, `squeal-ps`'s model). `path.posix.relative` for two
//! absolute paths is [`crate::work::next_step_text::posix_relative`].

/// `path.posix.normalize(path)`: `.` and `..` resolved (`..` above the root dropped for an
/// absolute path, kept for a relative one), repeated `/` folded, a trailing `/` kept; `.` for
/// an empty or fully cancelled relative path.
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

#[cfg(test)]
mod tests {
    use super::normalize;

    #[test]
    fn normalizes_as_node_path_posix() {
        for (path, normal) in [
            ("", "."),
            ("/", "/"),
            ("//", "/"),
            (".", "."),
            ("./", "./"),
            ("a//b/./c/", "a/b/c/"),
            ("/a/b/../c", "/a/c"),
            ("/..", "/"),
            ("/../a/", "/a/"),
            ("..", ".."),
            ("../a/..", ".."),
            ("../../a", "../../a"),
            ("a/..", "."),
            ("a/../", "./"),
            ("a/../..", ".."),
            ("/p/x/../bin/squeal", "/p/bin/squeal"),
        ] {
            assert_eq!(normalize(path), normal, "{path:?}");
        }
    }
}
