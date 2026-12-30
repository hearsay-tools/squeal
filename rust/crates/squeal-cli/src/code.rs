//! `squeal code` with or without paths (spec 032 D10, Slice 1a), as `codeCommand` in `src/cli/code.ts`
//! answers it: exit 0 with a report, 1 when the stores cannot answer, 2 on a usage error.
//!
//! With no live daemon, the text report leads with the no-daemon notice
//! (`squeal_status::notice`, row 032-22), as `status` does.
//!

use std::path::Path;

use squeal_code::{CodeReads, CodeReport, Collation, ReportOptions};
use squeal_json::{JsString, Value};
use squeal_status::open;
use squeal_store::layout::{StorePaths, find_worktree_root, resolve_common_dir, worktree_id_for};
use squeal_store::repos::{daemon_liveness, wait_consumer, worktree};
use squeal_store::{ReadOptions, Snapshot, StoreError, StoreKind};

use crate::{Io, status_wait::look::Look};

/// `CODE_USAGE`.
const USAGE: &str = "squeal code [<path>...] [--changed | --told] [--json]";
const OPTIONS: [&str; 3] = ["--json", "--changed", "--told"];

/// What a read of the stores gives.
enum Answer {
    /// The report, and whether a daemon validates the worktree (`live !== null`).
    Report(Box<CodeReport>, Option<String>),
    /// Why the code store gave no answer.
    None(String),
    /// `StatusUnavailable`: the main store gave none.
    Unavailable {
        reason: &'static str,
        /// JavaScript text, as `open::Unavailable` keeps it.
        message: JsString,
    },
}

/// `squeal code <args>`.
pub fn code(args: &[String], io: &mut Io<'_>) -> u8 {
    if args
        .iter()
        .any(|a| a == "--base" || a.starts_with("--base="))
    {
        return crate::code_gate::run(args, io);
    }
    let has = |flag: &str| args.iter().any(|a| a == flag);
    let (json, changed, told) = (has("--json"), has("--changed"), has("--told"));
    if let Some(unknown) = args
        .iter()
        .find(|a| a.starts_with("--") && !OPTIONS.contains(&a.as_str()))
    {
        let _ = write!(
            io.stderr,
            "squeal code: unknown option \"{unknown}\"\n\nUsage: {USAGE}\n"
        );
        return 2;
    }
    if changed && told {
        let _ = write!(
            io.stderr,
            "squeal code: --changed and --told do not combine\n\nUsage: {USAGE}\n"
        );
        return 2;
    }
    let shell = wait_consumer(|name| (io.env)(name));
    let collation = Collation::from_env(|name| (io.env)(name));
    let options = ReportOptions {
        changed,
        told,
        shell: &shell,
        collation: &collation,
    };
    let cwd = io.cwd.clone();
    let look = crate::status_wait::look::first(&io.cwd);
    let command = squeal_status::harness::status_command(io.env, &exe());
    let read = || read(&cwd, io.now, &options, args, &command.to_string_lossy());
    let mut answer = read();
    if let Answer::Report(report, Some(socket)) = &answer
        && pending(report)
    {
        let deadline = std::time::Instant::now() + std::time::Duration::from_millis(750);
        sync(socket.clone(), deadline);
        loop {
            let left = deadline.saturating_duration_since(std::time::Instant::now());
            std::thread::sleep(left.min(std::time::Duration::from_millis(50)));
            answer = read();
            if !matches!(&answer,Answer::Report(r,_) if pending(r))
                || std::time::Instant::now() >= deadline
            {
                break;
            }
        }
        return print(answer, json, &collation, None, look, io);
    }
    // Spec 026 D2.4: with no daemon, edits on disk the stores do not hold yet are named first.
    let notice = match &answer {
        Answer::Report(_, None) if !json => {
            squeal_status::notice::no_daemon_notice(&cwd, io.now, &command)
        }
        _ => None,
    };
    print(answer, json, &collation, notice, look, io)
}

pub(crate) fn relative(root: &Path, cwd: &Path, arg: &str) -> String {
    squeal_text::work::next_step_text::posix_relative(
        &root.to_string_lossy().as_ref().into(),
        &cwd.join(arg).to_string_lossy().as_ref().into(),
    )
    .to_string_lossy()
    .into_owned()
}
/// A stored file identity as one shell argument in the caller's directory.
pub(crate) fn path_word(cwd: &Path, root: &Path, path: &str) -> String {
    squeal_text::words::path_word(&relative(cwd, root, path).into()).to_string()
}

pub(crate) fn selected(root: &Path, cwd: &Path, args: &[String]) -> Result<Vec<String>, String> {
    args.iter()
        .filter(|a| !a.starts_with("--"))
        .map(|a| {
            let p = relative(root, cwd, a);
            if p.starts_with("..") {
                Err(format!(
                    "\"{p}\" is outside the worktree {}",
                    root.display()
                ))
            } else {
                Ok(p)
            }
        })
        .collect()
}

/// Shared D8 read boundary. Never hold a transaction across a daemon wait.
pub(crate) fn with_store<T>(
    cwd: &Path,
    mut f: impl FnMut(&Snapshot<'_>, &Path, &StorePaths, &str) -> Result<T, StoreError>,
) -> Result<T, open::Unavailable> {
    let root = find_worktree_root(cwd).ok_or_else(|| open::outside(cwd))?;
    let common = resolve_common_dir(&root)
        .ok()
        .flatten()
        .ok_or_else(|| open::outside(cwd))?;
    let paths = StorePaths::of(&common);
    let id = worktree_id_for(&root).map_err(|e| open::Unavailable {
        reason: "store-unreadable",
        message: format!("status unavailable, store unreadable: {e}").into(),
    })?;
    squeal_store::read(&paths.store, StoreKind::Main, |main| {
        f(main, &root, &paths, &id)
    })
    .map_err(|e| open::unavailable_of(&e, &paths))
}
fn read(
    cwd: &Path,
    now: f64,
    options: &ReportOptions<'_>,
    args: &[String],
    command: &str,
) -> Answer {
    with_store(cwd, |main, root, paths, id| {
        let names = match selected(root, cwd, args) {
            Ok(n) => n,
            Err(message) => return Ok(Answer::None(message)),
        };
        let loaded = squeal_policy::load_policy(root);
        let policy = loaded.typed();
        if !policy.complexity.enabled {
            return Ok(Answer::None(
                "Complexity is off: complexity.enabled is false in squeal.config.json.".into(),
            ));
        }
        let disk = |file: &squeal_code::store::CodeFile| {
            disk_blob(root, &file.path, &file.blob, false)
                .ok()
                .flatten()
        };
        let named = (!names.is_empty()).then_some(squeal_code::report::Named {
            paths: &names,
            disk: &disk,
            command,
            policy: &loaded.policy,
        });
        // TypeScript opens the code store with its busy timeout and no retry; any failure inside is
        // "cannot be read" (`withCode`).
        let report =
            squeal_store::read_with(&paths.code, StoreKind::Code, ReadOptions::ONCE, |code| {
                squeal_code::report::read_report(
                    main,
                    &CodeReads::new(code),
                    id,
                    &policy.complexity,
                    options,
                    named.as_ref(),
                )
            });
        let report = match report {
            Ok(report) => report,
            Err(StoreError::Missing { .. }) => {
                return Ok(Answer::None(
                    "Complexity: no file counted yet; the daemon counts once it runs.".into(),
                ));
            }
            Err(_) => return Ok(Answer::None("The code store cannot be read.".into())),
        };
        // Whether a daemon validates: without one, the text leads with the no-daemon notice.
        let record = worktree(main, id)?;
        let live = daemon_liveness(record.as_ref().and_then(|w| w.daemon.as_ref()), now, None);
        Ok(Answer::Report(
            Box::new(report),
            record
                .and_then(|r| r.daemon)
                .filter(|_| live.is_alive())
                .map(|d| d.socket_path),
        ))
    })
    .unwrap_or_else(|why| Answer::Unavailable {
        reason: why.reason,
        message: why.message,
    })
}

/// `print`: the report, or why there is none.
fn print(
    answer: Answer,
    json: bool,
    collation: &Collation,
    notice: Option<squeal_json::JsString>,
    look: Look,
    io: &mut Io<'_>,
) -> u8 {
    let (text, code) = match answer {
        Answer::Report(report, _) => {
            let text = if json {
                let mut value = squeal_code::report_json(&report);
                look.tell(&mut value);
                format!("{}\n", squeal_json::to_string_pretty(&value))
            } else {
                look.lead(io.stdout);
                let lead = notice.map_or(String::new(), |n| format!("{}\n", n.to_string_lossy()));
                lead + &squeal_code::format_code_report(&report, &|a, b| collation.compare(a, b))
            };
            (text, look.code(0))
        }
        Answer::None(message) if json => {
            let value =
                squeal_json::object! { "v" => 1i64, "available" => false, "message" => message };
            (format!("{}\n", squeal_json::to_string_pretty(&value)), 1)
        }
        Answer::None(message) => (format!("{message}\n"), 1),
        Answer::Unavailable { reason, message } if json => {
            let value: Value = squeal_json::object! {
                "schemaVersion" => 1i64, "available" => false, "reason" => reason, "message" => message
            };
            (format!("{}\n", squeal_json::to_string_pretty(&value)), 1)
        }
        // A text sink writes a lone surrogate as U+FFFD, as Node's stdout does.
        Answer::Unavailable { message, .. } => (format!("{}\n", message.to_string_lossy()), 1),
    };
    let _ = io.stdout.write_all(text.as_bytes());
    code
}

/// This binary, which the notice names where TypeScript names its bundle.
fn exe() -> std::path::PathBuf {
    std::env::current_exe().unwrap_or_default()
}

fn pending(report: &CodeReport) -> bool {
    report
        .files
        .iter()
        .any(|f| matches!(f.reason, squeal_code::report::FileReason::Pending { .. }))
}
// Even connect can block on a full Unix accept queue. A late connection must not send.
fn sync(socket: String, deadline: std::time::Instant) {
    use std::{io::Write, os::unix::net::UnixStream};
    let _ = std::thread::Builder::new().spawn(move || {
        if let Ok(mut stream) = UnixStream::connect(socket)
            && std::time::Instant::now() < deadline
            && stream.set_nonblocking(true).is_ok()
        {
            let _ = stream.write_all(b"{\"type\":\"sync\"}\n");
        }
    });
}

/// Code compares regular files only; lint also hashes symlink text as git does.
pub(crate) fn disk_blob(
    root: &Path,
    path: &str,
    blob: &str,
    links: bool,
) -> std::io::Result<Option<(String, i64)>> {
    use squeal_keys::files::{ObjectFormat, blob_hash};
    use std::{fs::File, io::Read, os::unix::fs::OpenOptionsExt};
    let mut file = root.to_owned();
    for component in Path::new(path).components() {
        match component {
            std::path::Component::Normal(c) => file.push(c),
            std::path::Component::CurDir => (),
            _ => return Ok(None),
        }
    }
    let mut bytes = Vec::new();
    match File::options()
        .read(true)
        .custom_flags(libc::O_NONBLOCK | libc::O_NOFOLLOW)
        .open(&file)
    {
        Ok(mut f) => {
            if !f.metadata()?.is_file() {
                return Ok(None);
            }
            f.read_to_end(&mut bytes)?;
        }
        Err(e) if links && e.raw_os_error() == Some(libc::ELOOP) => {
            bytes = std::fs::read_link(file)?
                .into_os_string()
                .into_encoded_bytes()
        }
        Err(e)
            if matches!(
                e.kind(),
                std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory
            ) =>
        {
            return Ok(None);
        }
        Err(e) => return Err(e),
    }
    let format = if blob.len() == 64 {
        ObjectFormat::Sha256
    } else {
        ObjectFormat::Sha1
    };
    Ok(Some((blob_hash(&bytes, format), bytes.len() as i64)))
}
