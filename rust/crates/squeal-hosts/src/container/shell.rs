//! One shell stays open in a container that passed every check. It answers in
//! 3 ms what a `docker exec` of its own answers in 45 (032-888).
//!
//! It is a process of one start of one container: `docker exec` got the full
//! ID, and no process outlives its container's end. So an answer to a question
//! proves that this start still ran after the question was asked. Which start
//! that is, a look that began after its first answer tells (`Verified`).
//!
//! `ask` takes the shell and gives it back only with a whole answer. One that
//! was late, broken or cancelled is gone, and nothing can read what it still
//! says. Its input closes with it, and that ends the shell in the container,
//! also when this process was killed.
use super::docker::nonce;
use crate::process::group::GroupProcess;
use std::{
    io::{Read, Write},
    process::ChildStdin,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{Receiver, RecvTimeoutError, channel},
    },
    thread,
    time::{Duration, Instant},
};

/// The import graph of a large project is the longest answer.
const LIMIT: usize = 64 << 20;

pub(super) fn quoted(word: &str) -> String {
    format!("'{}'", word.replace('\'', r"'\''"))
}

pub(super) struct Shell {
    // Closed before the client is killed.
    input: ChildStdin,
    said: Receiver<Vec<u8>>,
    name: String,
    asked: u64,
    _client: GroupProcess,
}

impl Shell {
    /// `None` if the client has no pipes.
    pub fn new(client: GroupProcess) -> Option<Self> {
        let (input, mut output) = client.pipes()?;
        let (tx, said) = channel();
        let read = move || {
            let mut bytes = [0; 8192];
            while let Ok(n @ 1..) = output.read(&mut bytes) {
                if tx.send(bytes[..n].to_vec()).is_err() {
                    return;
                }
            }
        };
        thread::Builder::new().spawn(read).ok()?;
        Some(Self {
            input,
            said,
            name: format!("{}{}", nonce(), nonce()),
            asked: 0,
            _client: client,
        })
    }

    /// What `script` prints with `word` as `$1`, and what `meanwhile` returns.
    /// No answer if the script fails or takes longer than `limit`.
    pub fn ask<T>(
        mut self,
        script: &str,
        word: &str,
        limit: Duration,
        cancel: Option<&AtomicBool>,
        meanwhile: impl FnOnce() -> T,
    ) -> (T, Option<(Self, String)>) {
        self.asked += 1;
        let tag = format!("{}.{}", self.name, self.asked);
        let word = quoted(word);
        let question = format!(
            "echo {tag}\n(set -- {word}\n{script}\n) </dev/null 2>/dev/null\nprintf '\\n{tag} %s\\n' \"$?\"\n"
        );
        let end = Instant::now() + limit;
        let sent = self.input.write_all(question.as_bytes()).is_ok();
        let value = meanwhile();
        let answer = if sent {
            self.hear(&tag, end, cancel)
        } else {
            None
        };
        (value, answer.map(|said| (self, said)))
    }

    fn hear(&self, tag: &str, end: Instant, cancel: Option<&AtomicBool>) -> Option<String> {
        let (first, last) = (format!("{tag}\n"), format!("\n{tag} "));
        let mut said = Vec::new();
        loop {
            // What came during `meanwhile` counts, however long that took.
            let left = end.saturating_duration_since(Instant::now());
            match self.said.recv_timeout(left.min(Duration::from_millis(20))) {
                Ok(more) => said.extend(more),
                Err(RecvTimeoutError::Disconnected) => return None,
                Err(RecvTimeoutError::Timeout) if left.is_zero() => return None,
                Err(RecvTimeoutError::Timeout) => (),
            }
            if cancel.is_some_and(|c| c.load(Ordering::Acquire)) || said.len() > LIMIT {
                return None;
            }
            if said.ends_with(b"\n") {
                let text = str::from_utf8(&said).ok()?;
                let body = text.strip_prefix(&first)?;
                if let Some((body, code)) = body.rsplit_once(&last) {
                    return (code == "0\n").then(|| body.to_owned());
                }
            }
        }
    }
}
