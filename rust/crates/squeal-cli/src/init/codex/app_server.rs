//! `codex app-server`: JSON-RPC, one message per line on stdio (`AppServer` of
//! `src/cli/codex/trust.ts`). Squeal asks Codex; Codex writes its own config.

use std::io::{BufRead, BufReader, Read, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, Command, ExitStatus, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use squeal_json::{Object, Value};

/// How long `codex app-server` may stay silent on one request.
pub(super) const TIMEOUT: Duration = Duration::from_secs(10);

/// A failure of the app-server conversation, said in one line.
pub(super) struct AppServerError(pub(super) String);

enum Event {
    Line(String),
    Eof,
}

pub(super) struct AppServer {
    child: Child,
    stdin: Option<ChildStdin>,
    lines: Receiver<Event>,
    last_stderr: Arc<Mutex<String>>,
    stderr_done: Receiver<()>,
    next_id: i64,
    timeout: Duration,
    /// Set once the process failed, exited or spoke out of protocol; every request then fails.
    failure: Option<String>,
}

impl AppServer {
    /// A started `codex app-server` in `cwd`, initialized.
    pub(super) fn open(cwd: &Path, timeout: Duration) -> Result<Self, AppServerError> {
        // PATH and CODEX_HOME as the user's environment has them.
        let mut child = Command::new("codex")
            .arg("app-server")
            .current_dir(cwd)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| {
                AppServerError(if e.kind() == std::io::ErrorKind::NotFound {
                    "codex is not on PATH; install the Codex CLI, or trust the hooks with /hooks in the Codex TUI".to_owned()
                } else {
                    format!("cannot start codex app-server: {e}")
                })
            })?;
        let (tx, lines) = mpsc::channel();
        if let Some(stdout) = child.stdout.take() {
            thread::spawn(move || read_lines(stdout, &tx));
        }
        let last_stderr = Arc::new(Mutex::new(String::new()));
        let (done_tx, stderr_done) = mpsc::channel();
        if let Some(stderr) = child.stderr.take() {
            let last = Arc::clone(&last_stderr);
            thread::spawn(move || {
                let mut reader = BufReader::new(stderr);
                let mut line = Vec::new();
                while reader.read_until(b'\n', &mut line).is_ok_and(|n| n > 0) {
                    let text = plain(&String::from_utf8_lossy(&line));
                    if !text.is_empty()
                        && let Ok(mut last) = last.lock()
                    {
                        *last = text;
                    }
                    line.clear();
                }
                let _ = done_tx.send(());
            });
        }
        let stdin = child.stdin.take();
        let mut server = Self {
            child,
            stdin,
            lines,
            last_stderr,
            stderr_done,
            next_id: 1,
            timeout,
            failure: None,
        };
        let mut info = Object::new();
        info.insert("name", "squeal");
        info.insert("title", Value::Null);
        info.insert("version", "0");
        let mut params = Object::new();
        params.insert("clientInfo", Value::Object(info));
        if let Err(error) = server.request("initialize", Value::Object(params)) {
            server.close();
            return Err(error);
        }
        server.notify("initialized", Value::Object(Object::new()));
        Ok(server)
    }

    fn send(&mut self, message: &Object) {
        if let Some(stdin) = self.stdin.as_mut() {
            // A dead app-server is reported by its exit.
            let text = squeal_json::to_string(&Value::Object(message.clone()));
            let _ = stdin
                .write_all(format!("{text}\n").as_bytes())
                .and_then(|()| stdin.flush());
        }
    }

    pub(super) fn notify(&mut self, method: &str, params: Value) {
        let mut message = Object::new();
        message.insert("method", method);
        message.insert("params", params);
        self.send(&message);
    }

    /// The `result` of `method`; an error on an error answer, an exit or silence.
    pub(super) fn request(&mut self, method: &str, params: Value) -> Result<Value, AppServerError> {
        if let Some(failure) = &self.failure {
            return Err(AppServerError(failure.clone()));
        }
        let id = self.next_id;
        self.next_id += 1;
        let mut message = Object::new();
        message.insert("id", id);
        message.insert("method", method);
        message.insert("params", params);
        self.send(&message);
        let deadline = Instant::now() + self.timeout;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            let line = match self.lines.recv_timeout(left) {
                Ok(Event::Line(line)) => line,
                Ok(Event::Eof) | Err(RecvTimeoutError::Disconnected) => {
                    let exited = self.exited(deadline);
                    return Err(self.fail(exited));
                }
                Err(RecvTimeoutError::Timeout) => {
                    // `Math.round(timeoutMs / 1000)`.
                    let secs = (self.timeout.as_millis() + 500) / 1000;
                    return Err(AppServerError(format!(
                        "codex app-server did not answer {method} within {secs} s"
                    )));
                }
            };
            let line = line.trim();
            if line.is_empty() {
                continue;
            }
            let Ok(message) = squeal_json::parse(line) else {
                let head: String = line.chars().take(120).collect();
                return Err(self.fail(format!(
                    "codex app-server wrote a line that is not JSON: {head}"
                )));
            };
            // A message with a method is a notification or a request from Codex, never an answer.
            let answer = message
                .as_object()
                .is_some_and(|m| m.get("method").is_none())
                && same_id(&message["id"], id);
            if !answer {
                continue;
            }
            if let Some(error) = message.get("error") {
                let reason = match error {
                    Value::Object(_) => js_string(error.get("message")),
                    other => js_string(Some(other)),
                };
                return Err(AppServerError(format!(
                    "codex app-server refused {method}: {reason}"
                )));
            }
            return Ok(message.get("result").cloned().unwrap_or(Value::Null));
        }
    }

    fn fail(&mut self, message: String) -> AppServerError {
        let failure = self.failure.get_or_insert(message).clone();
        AppServerError(failure)
    }

    /// `codex app-server exited (<signal> | code <n>)[: <last stderr line>]`, once it has.
    fn exited(&mut self, deadline: Instant) -> String {
        let status = loop {
            match self.child.try_wait() {
                Ok(Some(status)) => break Some(status),
                Ok(None) if Instant::now() < deadline => thread::sleep(Duration::from_millis(10)),
                _ => break None,
            }
        };
        // "close", not "exit": the last stderr line is read by then.
        let _ = self.stderr_done.recv_timeout(Duration::from_secs(1));
        let last = self
            .last_stderr
            .lock()
            .map(|l| l.clone())
            .unwrap_or_default();
        let why = if last.is_empty() {
            String::new()
        } else {
            format!(": {last}")
        };
        format!(
            "codex app-server exited ({}){why}",
            status.map_or_else(|| "code null".to_owned(), describe)
        )
    }

    /// Ends stdin, waits a second, then kills; returns once the process is gone.
    pub(super) fn close(&mut self) {
        if matches!(self.child.try_wait(), Ok(Some(_))) {
            return;
        }
        drop(self.stdin.take());
        let deadline = Instant::now() + Duration::from_secs(1);
        while Instant::now() < deadline {
            if !matches!(self.child.try_wait(), Ok(None)) {
                return;
            }
            thread::sleep(Duration::from_millis(10));
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Drop for AppServer {
    fn drop(&mut self) {
        self.close();
    }
}

fn read_lines(stdout: impl Read, tx: &mpsc::Sender<Event>) {
    let mut reader = BufReader::new(stdout);
    let mut line = Vec::new();
    while reader.read_until(b'\n', &mut line).is_ok_and(|n| n > 0) {
        // A final line without its newline is never parsed, as in TypeScript.
        if line.last() == Some(&b'\n') {
            line.pop();
            if tx
                .send(Event::Line(String::from_utf8_lossy(&line).into_owned()))
                .is_err()
            {
                return;
            }
        }
        line.clear();
    }
    let _ = tx.send(Event::Eof);
}

fn same_id(value: &Value, id: i64) -> bool {
    match value {
        Value::Int(n) => *n == id,
        #[allow(clippy::cast_precision_loss)]
        Value::Real(x) => *x == id as f64,
        _ => false,
    }
}

/// JavaScript's `String(value)`, `undefined` for a missing one.
fn js_string(value: Option<&Value>) -> String {
    match value {
        None => "undefined".to_owned(),
        Some(Value::String(text)) => text.to_string_lossy().into_owned(),
        Some(Value::Array(items)) => items
            .iter()
            .map(|v| {
                if v.is_null() {
                    String::new()
                } else {
                    js_string(Some(v))
                }
            })
            .collect::<Vec<_>>()
            .join(","),
        Some(Value::Object(_)) => "[object Object]".to_owned(),
        Some(other) => squeal_json::to_string(other),
    }
}

/// `SIGTERM` or `code 1`, as Node's `close` event names them.
fn describe(status: ExitStatus) -> String {
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        if let Some(signal) = status.signal() {
            let name = match signal {
                1 => "SIGHUP",
                2 => "SIGINT",
                3 => "SIGQUIT",
                6 => "SIGABRT",
                9 => "SIGKILL",
                11 => "SIGSEGV",
                13 => "SIGPIPE",
                15 => "SIGTERM",
                _ => return format!("signal {signal}"),
            };
            return name.to_owned();
        }
    }
    status
        .code()
        .map_or_else(|| "code null".to_owned(), |code| format!("code {code}"))
}

/// A stderr line without terminal colour codes, trimmed.
fn plain(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut rest = line;
    while let Some(at) = rest.find("\u{1b}[") {
        out.push_str(&rest[..at]);
        let after = &rest[at + 2..];
        let end = after
            .find(|c: char| !(c.is_ascii_digit() || c == ';'))
            .unwrap_or(after.len());
        if after[end..].starts_with('m') {
            rest = &after[end + 1..];
        } else {
            out.push_str("\u{1b}[");
            rest = after;
        }
    }
    out.push_str(rest);
    // The last non-empty line of the chunk.
    out.lines()
        .map(str::trim)
        .rfind(|l| !l.is_empty())
        .unwrap_or("")
        .to_owned()
}

#[cfg(test)]
mod tests {
    use super::{js_string, plain};
    use squeal_json::parse;

    #[test]
    fn strips_colour_codes() {
        assert_eq!(plain("\u{1b}[31merror\u{1b}[0m: boom \n"), "error: boom");
    }

    #[test]
    fn strings_like_javascript() {
        assert_eq!(js_string(None), "undefined");
        assert_eq!(js_string(Some(&parse("\"no\"").unwrap())), "no");
        assert_eq!(js_string(Some(&parse("{}").unwrap())), "[object Object]");
        assert_eq!(js_string(Some(&parse("null").unwrap())), "null");
    }
}
