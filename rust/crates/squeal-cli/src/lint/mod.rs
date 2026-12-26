//! Read-only lint details. Check disk freshness after both transactions have closed.
mod text;
use crate::{Io, code};
use squeal_code::since::{SinceScope, code_since};
use squeal_json::{Object, Value, array, object};
use squeal_lint::{
    store::LintTx,
    surface::{CodeBound, Since, lint_changed, lint_details},
};
use squeal_store::{
    read_only::{ReadOnlyRefusal, open_read_only},
    repos::wait_consumer,
};
use std::path::Path;

pub fn run(args: &[String], io: &mut Io<'_>) -> u8 {
    if let Some(bad) = args
        .iter()
        .find(|a| a.starts_with("--") && !matches!(a.as_str(), "--json" | "--changed"))
    {
        let _ = writeln!(
            io.stderr,
            "squeal lint: unknown option \"{bad}\"\n\nUsage: squeal lint [<path>...] [--changed] [--json]"
        );
        return 2;
    }
    let changed = args.iter().any(|a| a == "--changed");
    let json = args.iter().any(|a| a == "--json");
    let shell = wait_consumer(|k| (io.env)(k));
    let look = crate::status_wait::look::first(&io.cwd);
    let read = code::with_store(&io.cwd, |main, root, paths, id| {
        let selected = match code::selected(root, &io.cwd, args) {
            Ok(p) => p,
            Err(e) => return Ok(Err(e)),
        };
        let policy = Value::Object(squeal_policy::load_policy(root).policy);
        if policy["lint"]["enabled"].as_bool() != Some(true) {
            return Ok(Err(
                "Lint is off: lint.enabled is false in squeal.config.json.".to_owned(),
            ));
        }
        let since = if changed {
            code_since(main, id, &shell)?
        } else {
            None
        };
        let bound = since.map(|s| {
            let scope = match s.scope {
                SinceScope::Session => Since::Session,
                SinceScope::Oldest => Since::Oldest,
            };
            (
                scope,
                CodeBound {
                    since: s.bound.since as i64,
                    gaps: s
                        .bound
                        .gaps
                        .into_iter()
                        .map(|(a, b)| (a as i64, b as i64))
                        .collect(),
                },
            )
        });
        let names = (!selected.is_empty()).then_some(selected.as_slice());
        let data = report(
            &paths.lint,
            id,
            names,
            changed,
            bound.as_ref().map(|(s, b)| (*s, b)),
        );
        Ok(data
            .map(|v| (root.to_owned(), selected, v))
            .ok_or_else(|| "The lint store cannot be read.".into()))
    });
    let mut value = match read {
        Err(e) => e.to_object().into(),
        Ok(Err(e)) => object! {"v"=>1i64,"available"=>false,"message"=>e},
        Ok(Ok((root, names, data))) => on_disk(&root, names, data, changed),
    };
    let ok = value["available"].as_bool() == Some(true);
    if json {
        look.tell(&mut value);
        let _ = writeln!(io.stdout, "{}", squeal_json::to_string_pretty(&value));
    } else if !ok {
        let _ = writeln!(io.stdout, "{}", value["message"].as_js_str().unwrap());
    } else {
        let command = squeal_status::harness::status_command(
            io.env,
            &std::env::current_exe().unwrap_or_default(),
        );
        if let Some(lead) = squeal_status::notice::no_daemon_notice(&io.cwd, io.now, &command) {
            let _ = writeln!(io.stdout, "{lead}");
        }
        look.lead(io.stdout);
        let _ = writeln!(io.stdout, "{}", text::format(&value));
    }
    look.code(u8::from(!ok))
}

fn report(
    path: &Path,
    id: &str,
    paths: Option<&[String]>,
    changed: bool,
    since: Option<(Since, &CodeBound)>,
) -> Option<Value> {
    // Do not call LintStoreSource here: it opens scratch stores read-write and may migrate.
    let empty = |reason: Option<String>| {
        let mut o = Object::new();
        if changed {
            o.insert(
                "since",
                since.map(|(scope, _)| match scope {
                    Since::Session => "session",
                    Since::Oldest => "oldest",
                }),
            );
            o.insert("entries", array![]);
        } else {
            o.insert("files", array![]);
            o.insert("notLinted", array![]);
            o.insert("waiting", paths.unwrap_or_default());
            for k in ["pending", "stale", "unknown"] {
                o.insert(k, 0i64);
            }
            o.insert("unknownFiles", array![]);
            if reason.is_none() {
                o.insert("linting", object! {"done"=>0i64,"total"=>0i64});
            }
        }
        if let Some(r) = reason {
            o.insert("unreadable", r);
        }
        Some(o.into())
    };
    if !path.exists() {
        return empty(None);
    }
    let db = match open_read_only(path, 5000) {
        Ok(db) => db,
        Err(ReadOnlyRefusal::Unreadable(e))
            if e.contains("not a database") || e.contains("malformed") =>
        {
            return empty(Some(format!("the file is damaged (Error: {e})")));
        }
        Err(_) => return None,
    };
    let tx = db.connection().unchecked_transaction().ok()?;
    let version: i64 = tx
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .ok()?;
    if version > 1 {
        return empty(Some(format!(
            "a newer Squeal made it (schema {version}; this one reads 1)"
        )));
    }
    if version != 1 {
        return None;
    }
    let store = LintTx::new(&tx);
    let result = if changed {
        lint_changed(&store, id, since, paths)
    } else {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .ok()?
            .as_millis() as i64;
        lint_details(&store, id, now, paths)
    }
    .ok()?;
    (!db.changed()).then_some(result)
}

fn moved(root: &Path, f: &Value) -> Option<(&'static str, String)> {
    if !matches!(f["outcome"].as_str(), Some("pass" | "fail")) {
        return None;
    }
    let blob = f["blob"].as_str()?;
    match code::disk_blob(root, f["path"].as_str()?, blob, true) {
        Ok(Some((now, _))) if now == blob => None,
        Ok(Some(_)) => Some(("pending", "changed on disk since its lint".into())),
        Ok(None) => Some(("pending", "no longer a file on disk since its lint".into())),
        Err(e) => {
            let why = match e.raw_os_error() {
                Some(libc::EACCES) => "EACCES".into(),
                Some(libc::EPERM) => "EPERM".into(),
                Some(libc::ELOOP) => "ELOOP".into(),
                _ => e.to_string(),
            };
            Some(("unknown", format!("Squeal could not read it: {why}")))
        }
    }
}
fn on_disk(root: &Path, names: Vec<String>, data: Value, changed: bool) -> Value {
    let mut o = Object::new();
    o.insert("v", 1i64);
    o.insert("available", true);
    if !changed {
        o.insert("paths", (!names.is_empty()).then_some(names));
    }
    for (k, v) in data.as_object().unwrap().iter() {
        o.insert(k, v.clone());
    }
    let key = if changed { "entries" } else { "files" };
    let mut entries = data[key].as_array().unwrap().clone();
    for f in &mut entries {
        if let Some((state, reason)) = moved(root, f)
            && let Value::Object(file) = f
        {
            file.insert("outcome", state);
            file.insert("reason", reason);
            if !changed {
                o.insert(
                    state,
                    o.get(state).and_then(Value::as_i64).unwrap_or_default() + 1,
                );
            }
        }
    }
    o.insert(key, entries);
    o.into()
}
