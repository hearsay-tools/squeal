//! `src/core/status/next-step-text.ts`: a group's next step in words, its paths in the command.

use squeal_json::JsString;

use crate::js;
use crate::words::{path_word, plural};
use crate::work::next_step::{NextStep, Step};

/// `PATHS_IN_COMMAND`: the paths a group's command names before `<test file>...`.
pub const PATHS_IN_COMMAND: usize = 3;

/// `stepText(step, paths, command)`: `` `squeal retry a.test.ts` runs it once ``, or empty.
pub fn step_text(step: &Step, paths: &[JsString], command: &JsString) -> JsString {
    let n = paths.len();
    let it = if n == 1 { "it" } else { "them" };
    let cmd = step_command(step, paths, command);
    match step {
        Step::Retry { again, note, all } => {
            let cmd = cmd.unwrap_or_default();
            if *again {
                let one = if n == 1 {
                    "this one file"
                } else {
                    "each of them"
                };
                return js![
                    "after an environment failure, `",
                    cmd,
                    "` runs ",
                    one,
                    " again"
                ];
            }
            let runs = if n == 1 {
                "runs it once"
            } else {
                "runs each once"
            };
            let every = all.map_or("every test file".to_owned(), |a| {
                format!("all {}", plural(a, "test file"))
            });
            let all = if n > PATHS_IN_COMMAND {
                js![
                    ", `",
                    command,
                    " run --all --wait` runs ",
                    every,
                    " not current here"
                ]
            } else {
                JsString::new()
            };
            let note = replace_all(&JsString::from(note.as_str()), "{it}", &it.into());
            js!["`", cmd, "` ", runs, all, note]
        }
        Step::Command { said: true, .. } => JsString::new(),
        Step::Command { text, .. } | Step::Shell { text, .. } => {
            fill(&(*text).into(), cmd.as_ref(), command, it)
        }
        Step::None { text } => fill(&(*text).into(), None, command, it),
    }
}

/// `reasonWords(next, paths, command)`: a group's reason, `{command}` its step's.
pub fn reason_words(next: &NextStep, paths: &[JsString], command: &JsString) -> JsString {
    let cmd = step_command(&next.step, paths, command);
    let it = if paths.len() == 1 { "it" } else { "them" };
    fill(&next.reason, cmd.as_ref(), command, it)
}

/// `stepCommand(step, paths, command)`: the command with its paths, each one shell word;
/// `None` for none.
pub fn step_command(step: &Step, paths: &[JsString], command: &JsString) -> Option<JsString> {
    match step {
        Step::Retry { again, .. } => {
            let files = if paths.len() > PATHS_IN_COMMAND {
                JsString::from("<test file>...")
            } else {
                let words: Vec<JsString> = paths.iter().map(path_word).collect();
                js::join(&words, " ")
            };
            let reason = if *again { " --reason environment" } else { "" };
            Some(js![command, " retry ", files, reason])
        }
        Step::Command { args, .. } => Some(js![command, " ", args]),
        Step::Shell { command, .. } => Some(command.clone()),
        Step::None { .. } => None,
    }
}

/// `fill(text, cmd, command, it)`: `{command}` in backticks, `{squeal}` the CLI, `{its}` and
/// `{it}`, in that order, each by `String.prototype.replaceAll`.
pub fn fill(text: &JsString, cmd: Option<&JsString>, command: &JsString, it: &str) -> JsString {
    let cmd = cmd.map_or(JsString::new(), |c| js!["`", c, "`"]);
    let its = if it == "it" { "its" } else { "their" };
    let text = replace_all(text, "{command}", &cmd);
    let text = replace_all(&text, "{squeal}", command);
    let text = replace_all(&text, "{its}", &its.into());
    let text = replace_all(&text, "{it}", &it.into());
    replace_all(&text, LITERAL, &"{".into())
}

/// A brace that `fill` takes for no template. No path holds a NUL.
const LITERAL: &str = "{\0";

/// A name from the project for a text that goes through `fill`, which then prints it as it is.
pub fn literal(name: &JsString) -> JsString {
    replace_all(name, "{", &LITERAL.into())
}

/// `text.replaceAll(search, replacement)` for a string `search` (ECMA-262 `GetSubstitution`
/// with no captures): every match in `text`, left to right, takes `replacement` with `$$` as
/// `$`, `$&` as the match, `` $` `` as the text before it and `$'` as the text after it; any
/// other `$` stays. `search` is never empty here.
pub fn replace_all(text: &JsString, search: &str, replacement: &JsString) -> JsString {
    let hay: Vec<u16> = text.units().collect();
    let needle: Vec<u16> = search.encode_utf16().collect();
    let rep: Vec<u16> = replacement.units().collect();
    let mut positions = Vec::new();
    let mut at = 0;
    while at + needle.len() <= hay.len() {
        if hay[at..at + needle.len()] == needle[..] {
            positions.push(at);
            at += needle.len().max(1);
        } else {
            at += 1;
        }
    }
    let mut out = Vec::with_capacity(hay.len());
    let mut end = 0;
    for p in positions {
        out.extend_from_slice(&hay[end..p]);
        substitute(&mut out, &rep, &hay, p, needle.len());
        end = p + needle.len();
    }
    out.extend_from_slice(&hay[end..]);
    JsString::from_utf16(out)
}

/// `GetSubstitution(matched, str, position, [], undefined, replacement)`.
fn substitute(out: &mut Vec<u16>, rep: &[u16], hay: &[u16], position: usize, len: usize) {
    let dollar = u16::from(b'$');
    let mut i = 0;
    while i < rep.len() {
        let next = rep.get(i + 1).copied();
        if rep[i] == dollar {
            match next.and_then(|u| u8::try_from(u).ok()) {
                Some(b'$') => out.push(dollar),
                Some(b'&') => out.extend_from_slice(&hay[position..position + len]),
                Some(b'`') => out.extend_from_slice(&hay[..position]),
                Some(b'\'') => out.extend_from_slice(&hay[(position + len).min(hay.len())..]),
                _ => {
                    out.push(dollar);
                    i += 1;
                    continue;
                }
            }
            i += 2;
        } else {
            out.push(rep[i]);
            i += 1;
        }
    }
}

/// `fromBase(base, path)`: `path`, relative to the worktree root, as a command run from `base`
/// names it. `base` absent, `""` or absolute keeps the root's reading.
pub fn from_base(base: Option<&JsString>, path: &JsString) -> JsString {
    match base {
        Some(b) if !b.is_empty() && b.units().next() != Some(u16::from(b'/')) => {
            posix_relative(b, path)
        }
        _ => path.clone(),
    }
}

/// `posix.resolve(p)`'s segments, against a working directory of `/`. Node resolves a relative
/// path against `process.cwd()`; `fromBase`'s `base` and `path` never climb above it
/// (`NOTES.md`), so the working directory cancels out of `relative`.
fn resolved(p: &JsString) -> Vec<Vec<u16>> {
    let slash = u16::from(b'/');
    let dot = [u16::from(b'.')];
    let dots = [u16::from(b'.'), u16::from(b'.')];
    let units: Vec<u16> = p.units().collect();
    let mut out: Vec<Vec<u16>> = Vec::new();
    for segment in units.split(|u| *u == slash) {
        if segment.is_empty() || segment == dot {
            continue;
        }
        if segment == dots {
            out.pop();
        } else {
            out.push(segment.to_vec());
        }
    }
    out
}

/// `path.posix.relative(from, to)`.
pub fn posix_relative(from: &JsString, to: &JsString) -> JsString {
    if from == to {
        return JsString::new();
    }
    let f = resolved(from);
    let t = resolved(to);
    let common = f.iter().zip(&t).take_while(|(a, b)| a == b).count();
    let mut parts: Vec<Vec<u16>> = vec!["..".encode_utf16().collect(); f.len() - common];
    parts.extend(t[common..].iter().cloned());
    JsString::from_utf16(parts.join(&u16::from(b'/')))
}
