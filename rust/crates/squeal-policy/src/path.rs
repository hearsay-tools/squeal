//! The path tests the validators use, over UTF-16 code units as Node's `node:path` (POSIX) reads
//! them: `insideRoot` of `policy-node-test.ts` and of `runner-host/remote/tree-wire.ts`,
//! `normalizeRuntimePath` of `keys/runtime-files.ts`, and `posix.normalize`, `join`, `basename`
//! and `extname`.

use squeal_json::JsString;

use crate::text::units;

const SLASH: u16 = b'/' as u16;
const DOT: u16 = b'.' as u16;
const BACKSLASH: u16 = b'\\' as u16;

/// `s.replaceAll("\\", "/")`.
pub(crate) fn forward_slashes(text: &[u16]) -> Vec<u16> {
    text.iter()
        .map(|&u| if u == BACKSLASH { SLASH } else { u })
        .collect()
}

fn ascii(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

/// `insideRoot` (`policy-node-test.ts`): relative, and not above the root once normalized.
pub(crate) fn inside_root(path: &[u16]) -> bool {
    let normal = normalize(&forward_slashes(path));
    let up = ascii("..");
    !(path.first() == Some(&SLASH) || normal == up || normal.starts_with(&ascii("../")))
}

/// `insideRoot` (`tree-wire.ts`): relative, `/`-separated, no empty, `.` or `..` part, no NUL,
/// not inside `.git`.
pub(crate) fn inside_tree(path: &JsString) -> bool {
    let path = units(path);
    if path.is_empty() || path[0] == SLASH || path.contains(&0) {
        return false;
    }
    let mut parts = path.split(|&u| u == SLASH);
    if parts.clone().next() == Some(&ascii(".git")[..]) {
        return false;
    }
    parts.all(|part| !part.is_empty() && part != [DOT] && part != [DOT, DOT])
}

/// `posix.normalize(path)`.
pub(crate) fn normalize(path: &[u16]) -> Vec<u16> {
    if path.is_empty() {
        return vec![DOT];
    }
    let absolute = path[0] == SLASH;
    let trailing = path[path.len() - 1] == SLASH;
    let mut out = normalize_string(path, !absolute);
    if out.is_empty() {
        return if absolute {
            vec![SLASH]
        } else if trailing {
            ascii("./")
        } else {
            vec![DOT]
        };
    }
    if trailing {
        out.push(SLASH);
    }
    if absolute {
        out.insert(0, SLASH);
    }
    out
}

/// Node's `normalizeString` for POSIX: `.` and `..` resolved, `..` kept above the root when
/// `above_root`.
fn normalize_string(path: &[u16], above_root: bool) -> Vec<u16> {
    let mut res: Vec<u16> = Vec::new();
    let (mut last_segment, mut last_slash, mut dots) = (0usize, -1isize, 0i32);
    let mut code = 0u16;
    for i in 0..=path.len() {
        if i < path.len() {
            code = path[i];
        } else if code == SLASH {
            break;
        } else {
            code = SLASH;
        }
        let i = i as isize;
        if code == SLASH {
            if last_slash == i - 1 || dots == 1 {
            } else if dots == 2 {
                let ends_up = res.len() >= 2
                    && last_segment == 2
                    && res[res.len() - 1] == DOT
                    && res[res.len() - 2] == DOT;
                if !ends_up {
                    if res.len() > 2 {
                        match res.iter().rposition(|&u| u == SLASH) {
                            None => {
                                res.clear();
                                last_segment = 0;
                            }
                            Some(at) => {
                                res.truncate(at);
                                let slash = res.iter().rposition(|&u| u == SLASH);
                                let slash = slash.map_or(-1, |s| s as isize);
                                last_segment = (res.len() as isize - 1 - slash) as usize;
                            }
                        }
                        last_slash = i;
                        dots = 0;
                        continue;
                    } else if !res.is_empty() {
                        res.clear();
                        last_segment = 0;
                        last_slash = i;
                        dots = 0;
                        continue;
                    }
                }
                if above_root {
                    if !res.is_empty() {
                        res.push(SLASH);
                    }
                    res.extend([DOT, DOT]);
                    last_segment = 2;
                }
            } else {
                if !res.is_empty() {
                    res.push(SLASH);
                }
                res.extend(&path[(last_slash + 1) as usize..i as usize]);
                last_segment = (i - last_slash - 1) as usize;
            }
            last_slash = i;
            dots = 0;
        } else if code == DOT && dots != -1 {
            dots += 1;
        } else {
            dots = -1;
        }
    }
    res
}

/// `posix.join(a, b)`.
pub(crate) fn join(a: &[u16], b: &[u16]) -> Vec<u16> {
    let joined: Vec<u16> = match (a.is_empty(), b.is_empty()) {
        (true, true) => return vec![DOT],
        (false, true) => a.to_vec(),
        (true, false) => b.to_vec(),
        (false, false) => [a, &[SLASH], b].concat(),
    };
    normalize(&joined)
}

/// `posix.basename(path)`.
pub(crate) fn basename(path: &[u16]) -> &[u16] {
    let (mut start, mut end, mut matched_slash) = (0, None, true);
    for i in (0..path.len()).rev() {
        if path[i] == SLASH {
            if !matched_slash {
                start = i + 1;
                break;
            }
        } else if end.is_none() {
            matched_slash = false;
            end = Some(i + 1);
        }
    }
    end.map_or(&[][..], |end| &path[start..end])
}

/// `posix.extname(path)`.
pub(crate) fn extname(path: &[u16]) -> &[u16] {
    let (mut start_dot, mut start_part, mut end) = (None::<usize>, 0, None::<usize>);
    let (mut matched_slash, mut pre_dot) = (true, 0i32);
    for i in (0..path.len()).rev() {
        let code = path[i];
        if code == SLASH {
            if !matched_slash {
                start_part = i + 1;
                break;
            }
            continue;
        }
        if end.is_none() {
            matched_slash = false;
            end = Some(i + 1);
        }
        if code == DOT {
            if start_dot.is_none() {
                start_dot = Some(i);
            } else if pre_dot != 1 {
                pre_dot = 1;
            }
        } else if start_dot.is_some() {
            pre_dot = -1;
        }
    }
    match (start_dot, end) {
        (Some(dot), Some(end))
            if pre_dot != 0 && !(pre_dot == 1 && dot == end - 1 && dot == start_part + 1) =>
        {
            &path[dot..end]
        }
        _ => &[],
    }
}

/// `normalizeRuntimePath(given)`: the exact file, or the error's message.
pub(crate) fn normalize_runtime_path(given: &JsString) -> Result<JsString, JsString> {
    let mut path = forward_slashes(&units(given));
    while path.starts_with(&[DOT, SLASH]) {
        path.drain(..2);
    }
    let parts: Vec<&[u16]> = path.split(|&u| u == SLASH).collect();
    let drive = path.len() >= 2
        && path[1] == b':' as u16
        && path[0] < 0x80
        && (path[0] as u8).is_ascii_alphabetic();
    let wild = path
        .iter()
        .any(|&u| "*?{}[]!".encode_utf16().any(|w| w == u));
    let reserved = parts.iter().any(|part| {
        [ascii(".."), ascii(".git"), ascii("node_modules")]
            .iter()
            .any(|r| r == part)
    });
    if path.is_empty()
        || path == [DOT]
        || path[0] == SLASH
        || drive
        || path.contains(&0)
        || wild
        || reserved
        || path.last() == Some(&SLASH)
    {
        return Err(crate::text::js!("invalid exact runtime file: ", given));
    }
    let kept: Vec<&[u16]> = parts
        .into_iter()
        .filter(|part| !part.is_empty() && *part != [DOT])
        .collect();
    Ok(JsString::from_utf16(kept.join(&SLASH)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn n(path: &str) -> String {
        String::from_utf16(&normalize(&ascii(path))).unwrap()
    }

    #[test]
    fn normalizes_as_node() {
        // `posix.normalize` on Node 26.13.0.
        for (path, normal) in [
            ("", "."),
            ("a/../..", ".."),
            ("../a", "../a"),
            ("a/./b/", "a/b/"),
            ("/../a", "/a"),
            ("a/..", "."),
            ("./", "./"),
            ("...", "..."),
            ("../../x/..", "../.."),
            ("ab/cd/../../..", ".."),
        ] {
            assert_eq!(n(path), normal, "{path}");
        }
        assert!(inside_root(&ascii("a/../b")));
        assert!(!inside_root(&ascii("a/../../b")));
        assert!(!inside_root(&ascii("a\\..\\..")));
        assert!(!inside_root(&ascii("/abs")));
    }

    #[test]
    fn names_and_extensions_as_node() {
        assert_eq!(
            basename(&ascii("a/b/jest.config.ts/")),
            ascii("jest.config.ts")
        );
        assert_eq!(extname(&ascii("jest.config.ts")), ascii(".ts"));
        assert_eq!(extname(&ascii(".ts")), ascii(""));
        assert_eq!(extname(&ascii("a.")), ascii("."));
        assert_eq!(extname(&ascii("..")), ascii(""));
    }
}
