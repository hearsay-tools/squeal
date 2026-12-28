//! What a panic leaves in the daemon's log (032-1093). A detached daemon's
//! stderr is /dev/null, so the default message reached nobody. Most panics end
//! only the work of their thread, and nothing is written of them. Written is
//! one that ends the daemon or a worktree's engine, once, by who knows that.
use crate::scratch::Scratch;
use std::{
    cell::RefCell,
    collections::VecDeque,
    io,
    panic::{self, PanicHookInfo},
    sync::{Mutex, MutexGuard, Once},
    thread::{self, ThreadId},
};

const KEPT: usize = 16;
const LONGEST: usize = 500;
/// The message of an `unwrap` of a lock whose holder panicked. It is no cause.
const POISON: &str = "PoisonError";

/// Panics that did not end the daemon, or not yet, the last at the end.
static SEEN: Mutex<VecDeque<(ThreadId, String)>> = Mutex::new(VecDeque::new());

thread_local! {
    static DAEMON: RefCell<Option<Scratch>> = const { RefCell::new(None) };
}

/// While it lives, a panic of this thread ends the daemon of a clone.
pub(crate) struct Watch(());

/// The line is written before the thread unwinds: a second panic on the way, or
/// a thread that it waits for, can keep it from coming back to its caller.
pub(crate) fn watch(scratch: &Scratch) -> Watch {
    static HOOK: Once = Once::new();
    // A development layout has no log.
    if scratch.is_live() {
        HOOK.call_once(|| {
            let before = panic::take_hook();
            panic::set_hook(Box::new(move |info| {
                before(info);
                met(info);
            }));
        });
        DAEMON.set(Some(scratch.clone()));
    }
    Watch(())
}

impl Drop for Watch {
    fn drop(&mut self) {
        DAEMON.set(None);
    }
}

fn met(info: &PanicHookInfo<'_>) {
    let text = describe(info);
    let daemon = DAEMON.try_with(|d| d.try_borrow_mut().ok()?.take());
    if let Ok(Some(scratch)) = daemon {
        let cause = text.contains(POISON).then(last).flatten();
        return scratch.log_panicked(&cause.unwrap_or(text));
    }
    let mut seen = seen();
    if text.contains(POISON) && !seen.is_empty() {
        return;
    }
    if seen.len() == KEPT {
        seen.pop_front();
    }
    seen.push_back((thread::current().id(), text));
}

fn seen() -> MutexGuard<'static, VecDeque<(ThreadId, String)>> {
    SEEN.lock().unwrap_or_else(|e| e.into_inner())
}

/// The last one, for a daemon that ends with an error after it.
pub(crate) fn last() -> Option<String> {
    seen().pop_back().map(|(_, text)| text)
}

/// The one that this thread has caught.
pub(crate) fn caught() -> Option<String> {
    let mut seen = seen();
    let at = seen
        .iter()
        .rposition(|(id, _)| *id == thread::current().id())?;
    seen.remove(at).map(|(_, text)| text)
}

/// Why an engine ended, if a panic did it: its own, or that of its write.
pub(crate) fn of_engine<T>(ended: &thread::Result<io::Result<T>>) -> Option<String> {
    match ended {
        Err(_) => caught().map(|panic| format!("it {panic}")),
        Ok(Err(e)) => Some(e.to_string()).filter(|why| why.contains("panicked at ")),
        Ok(Ok(_)) => None,
    }
}

fn describe(info: &PanicHookInfo<'_>) -> String {
    let place = info.location().map_or("?".into(), |at| {
        format!("{}:{}", source(at.file()), at.line())
    });
    let message = info.payload_as_str().unwrap_or("no message");
    let message = without_paths(&message.replace(['\n', '\r'], " "));
    let message: String = message.chars().take(LONGEST).collect();
    format!("panicked at {place}: {message}")
}

/// A file of this workspace is relative to it. Of any other the compiler has
/// the path on the computer that built it: its crate and the rest remain.
fn source(file: &str) -> &str {
    if !file.starts_with('/') {
        return file;
    }
    let from = file.rfind("/src/").unwrap_or(file.len());
    let from = file[..from].rfind('/').map_or(0, |at| at + 1);
    &file[from..]
}

/// `<path>` for each absolute path. One in quotes ends with them, any other
/// at a space.
fn without_paths(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let (mut before, mut rest) = (' ', text);
    while let Some(c) = rest.chars().next() {
        let starts = c == '/'
            && !before.is_alphanumeric()
            && rest[1..].starts_with(|c: char| !c.is_whitespace());
        let taken = if starts {
            out.push_str("<path>");
            let quoted = matches!(before, '"' | '\'' | '`').then(|| rest.find(before));
            let bare = || rest.find(|c: char| c.is_whitespace() || "\"'`,;()[]{}".contains(c));
            quoted.flatten().or_else(bare).unwrap_or(rest.len())
        } else {
            out.push(c);
            c.len_utf8()
        };
        before = c;
        rest = &rest[taken..];
    }
    out
}

#[cfg(test)]
#[test]
fn a_line_names_no_folder_of_a_computer() {
    let sources = [
        ("crates/a/src/b.rs", "crates/a/src/b.rs"),
        (
            "/home/me/.cargo/registry/src/index-1/x-1.2/src/y/z.rs",
            "x-1.2/src/y/z.rs",
        ),
        (
            "/rustc/abc/library/core/src/option.rs",
            "core/src/option.rs",
        ),
        ("/home/me/build.rs", "build.rs"),
    ];
    for (file, short) in sources {
        assert_eq!(source(file), short);
    }
    let messages = [
        (
            "no such file: /home/me/a.rs, again",
            "no such file: <path>, again",
        ),
        (
            "Err(\"/home/my work/a.rs\") and/or 1 / 2",
            "Err(\"<path>\") and/or 1 / 2",
        ),
        ("at src/a.rs", "at src/a.rs"),
        ("file:///home/é/a", "file:<path>"),
    ];
    for (message, short) in messages {
        assert_eq!(without_paths(message), short);
    }
}
