//! `squeal code` without paths (spec 032 D10, Slice 1a), as `codeCommand` in `src/cli/code.ts`
//! answers it: exit 0 with a report, 1 when the stores cannot answer, 2 on a usage error.
//!
//! Not in this build: paths (`code <path>`), the gate (`--base`), `--help`, and the one-line
//! notice text `code` prints with no live daemon when the stat cache holds files, which needs
//! `git status` (Wave 3); the report prints without it.

use std::path::Path;
use std::time::Duration;

use squeal_code::{CodeReads, CodeReport, Collation, ReportOptions, read_code_report};
use squeal_json::Value;
use squeal_store::layout::{StorePaths, find_worktree_root, resolve_common_dir, worktree_id_for};
use squeal_store::repos::{daemon_liveness, wait_consumer, worktree};
use squeal_store::{ReadOptions, Snapshot, StoreError, StoreKind};

use crate::Io;

/// `CODE_USAGE`.
const USAGE: &str = "squeal code [<path>...] [--changed | --told] [--json]";
const OPTIONS: [&str; 3] = ["--json", "--changed", "--told"];

/// What a read of the stores gives.
enum Answer {
    Report(Box<CodeReport>),
    /// Why the code store gave no answer.
    None(&'static str),
    /// `StatusUnavailable`: the main store gave none.
    Unavailable {
        reason: &'static str,
        message: String,
    },
}

/// `squeal code <args>`.
pub fn code(args: &[String], io: &mut Io<'_>) -> u8 {
    if args
        .iter()
        .any(|a| a == "--base" || a.starts_with("--base="))
    {
        return unsupported(io, "squeal code --base");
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
    if args.iter().any(|a| !a.starts_with("--")) {
        return unsupported(io, "squeal code <path>");
    }
    let shell = wait_consumer(|name| (io.env)(name));
    let collation = Collation::from_env(|name| (io.env)(name));
    let options = ReportOptions {
        changed,
        told,
        shell: &shell,
        collation: &collation,
    };
    let answer = read(&io.cwd.clone(), io.now, &options);
    print(answer, json, &collation, io)
}

fn unsupported(io: &mut Io<'_>, what: &str) -> u8 {
    let _ = writeln!(
        io.stderr,
        "{what}: not in this build (spec 032 D10, Slice 1a)"
    );
    2
}

fn unavailable(reason: &'static str, detail: String) -> Answer {
    Answer::Unavailable {
        reason,
        message: format!("status unavailable, {detail}"),
    }
}

/// `withStatusStore(cwd, ...)` around `answer`: the main store's read, and why it gave none.
fn read(cwd: &Path, now: f64, options: &ReportOptions<'_>) -> Answer {
    let common = find_worktree_root(cwd).and_then(|root| match resolve_common_dir(&root) {
        Ok(Some(common)) => Some((root, common)),
        _ => None,
    });
    let Some((root, common)) = common else {
        return unavailable(
            "no-store",
            format!("{} is not inside a git worktree", cwd.display()),
        );
    };
    let paths = StorePaths::of(&common);
    let read = squeal_store::read(&paths.store, StoreKind::Main, |main| {
        answer(main, &root, &paths, now, options)
    });
    match read {
        Ok(answer) => answer,
        Err(StoreError::Missing { store }) => unavailable(
            "no-store",
            format!("no Squeal store at {}", store.display()),
        ),
        Err(StoreError::Version { found, .. }) if found > squeal_store::SCHEMA_VERSION => {
            unavailable(
                "store-newer",
                format!("store version newer than this Squeal (store {found}, supported 1)"),
            )
        }
        Err(StoreError::Version { found, .. }) => unavailable(
            "store-unreadable",
            format!("store schema {found} is older than supported 1; start a daemon to migrate it"),
        ),
        Err(StoreError::Busy { waited, .. }) => unavailable(
            "timeout",
            format!(
                "store busy, waited {} ms: another process holds the store's lock; run the command again once it is released",
                waited.as_millis()
            ),
        ),
        Err(error) if is_corruption(&error) => unavailable(
            "store-unreadable",
            format!("store at {} is corrupt", paths.store.display()),
        ),
        Err(error) => unavailable("store-unreadable", format!("store unreadable: {error}")),
    }
}

/// SQLITE_CORRUPT or SQLITE_NOTADB (`isCorruption`).
fn is_corruption(error: &StoreError) -> bool {
    let StoreError::Sqlite { source, .. } = error else {
        return false;
    };
    source
        .sqlite_error()
        .is_some_and(|failure| matches!(failure.extended_code.get() & 0xff, 11 | 26))
}

/// One read inside the main store's transaction (`answer` in `src/cli/code.ts`).
fn answer(
    main: &Snapshot<'_>,
    root: &Path,
    paths: &StorePaths,
    now: f64,
    options: &ReportOptions<'_>,
) -> Result<Answer, StoreError> {
    let id = match worktree_id_for(root) {
        Ok(id) => id,
        Err(error) => {
            return Ok(unavailable(
                "store-unreadable",
                format!("store unreadable: {error}"),
            ));
        }
    };
    let policy = squeal_policy::read_policy(root);
    if !policy.complexity.enabled {
        return Ok(Answer::None(
            "Complexity is off: complexity.enabled is false in squeal.config.json.",
        ));
    }
    // TypeScript opens the code store with its busy timeout and no retry; any failure inside is
    // "cannot be read" (`withCode`).
    let once = ReadOptions {
        retry: Duration::ZERO,
        busy_timeout: Duration::from_millis(1_000),
    };
    let report = squeal_store::read_with(&paths.code, StoreKind::Code, once, |code| {
        read_code_report(
            main,
            &CodeReads::new(code),
            &id,
            &policy.complexity,
            options,
        )
    });
    let report = match report {
        Ok(report) => report,
        Err(StoreError::Missing { .. }) => {
            return Ok(Answer::None(
                "Complexity: no file counted yet; the daemon counts once it runs.",
            ));
        }
        Err(_) => return Ok(Answer::None("The code store cannot be read.")),
    };
    // Whether a daemon validates: without one, TypeScript's text leads with the notice of what
    // changed on disk since (`noDaemonNotice`), which runs `git status`, so Wave 3 adds it.
    let record = worktree(main, &id)?;
    let _live = daemon_liveness(record.as_ref().and_then(|w| w.daemon.as_ref()), now, None);
    Ok(Answer::Report(Box::new(report)))
}

/// `print`: the report, or why there is none.
fn print(answer: Answer, json: bool, collation: &Collation, io: &mut Io<'_>) -> u8 {
    let (text, code) = match answer {
        Answer::Report(report) => {
            let text = if json {
                format!(
                    "{}\n",
                    squeal_json::to_string_pretty(&squeal_code::report_json(&report))
                )
            } else {
                squeal_code::format_code_report(&report, &|a, b| collation.compare(a, b))
            };
            (text, 0)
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
        Answer::Unavailable { message, .. } => (format!("{message}\n"), 1),
    };
    let _ = io.stdout.write_all(text.as_bytes());
    code
}
