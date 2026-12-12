//! The golden's steps, run against a source: each call's result as the generator writes it.

use std::cell::RefCell;
use std::path::PathBuf;

use squeal_json::Value;
use squeal_ps::{ProcessTable, PsSource};

use super::{host, lock, num, number, obj, opt, row, strings};

/// The steps' changes to what a source reads next.
pub trait World {
    /// Applies the non-call step at `index` of the case's steps.
    fn change(&self, index: usize, step: &Value);
    fn file_key_path(&self, path: &str) -> PathBuf;
    fn uid(&self, uid: Option<f64>) -> Value;
}

/// Runs a case's steps: each call's result as the golden writes it.
pub fn run_steps(source: &dyn PsSource, steps: &Value, world: &dyn World) -> Vec<Value> {
    let mut tables: Vec<Option<ProcessTable>> = Vec::new();
    let mut results = Vec::new();
    for (index, step) in steps.as_array().expect("steps").iter().enumerate() {
        if step["op"] != "call" {
            world.change(index, step);
            continue;
        }
        let pid = || number(&step["pid"]);
        let mut table = None;
        let result = match step["method"].as_str().expect("method") {
            "properties" => obj([
                ("platform", Value::from(source.platform().as_str())),
                ("memoryKind", Value::from(source.memory_kind().as_str())),
                ("readsMarks", Value::Bool(source.reads_marks())),
            ]),
            "clockTicks" => num(source.clock_ticks()),
            "bootTime" => opt(source.boot_time()),
            "processTable" => {
                let pids: Option<Vec<f64>> = step
                    .get("pids")
                    .map(|p| p.as_array().expect("pids").iter().map(number).collect());
                let since = step.get("since").map(|i| {
                    let i = number(i) as usize;
                    tables[i].as_ref().expect("since names a table")
                });
                match source.process_table(pids.as_deref(), since) {
                    Ok(t) => {
                        let rows = t.iter().map(|r| row(r, |uid| world.uid(uid))).collect();
                        table = Some(t);
                        Value::Array(rows)
                    }
                    Err(e) => obj([("error", Value::from(e.to_string()))]),
                }
            }
            "cmdline" => strings(source.cmdline(pid())),
            "markOf" => source.mark_of(pid()).map_or(Value::Null, Value::from),
            "memory" => source.memory(pid()).map_or(Value::Null, |m| {
                obj([("bytes", num(m.bytes)), ("swapBytes", opt(m.swap_bytes))])
            }),
            "fds" => strings(source.fds(pid())),
            "locks" => source
                .locks()
                .map_or(Value::Null, |l| Value::Array(l.iter().map(lock).collect())),
            "fileKey" => {
                let path = world.file_key_path(step["path"].as_str().expect("path"));
                source.file_key(&path).map_or(Value::Null, Value::from)
            }
            "unixListeners" => source.unix_listeners().map_or(Value::Null, |l| {
                Value::Array(
                    l.iter()
                        .map(|u| obj([("fileInode", num(u.file_inode))]))
                        .collect(),
                )
            }),
            "pidNamespace" => source.pid_namespace().map_or(Value::Null, Value::from),
            "host" => host(&source.host()),
            other => panic!("unknown method {other}"),
        };
        results.push(result);
        tables.push(table);
    }
    results
}

pub fn outcome(results: Vec<Value>, commands: &RefCell<Vec<String>>) -> String {
    let commands = commands
        .borrow()
        .iter()
        .map(|c| Value::from(c.as_str()))
        .collect();
    squeal_json::to_string(&obj([
        ("results", Value::Array(results)),
        ("commands", Value::Array(commands)),
    ]))
}

/// The command line a runner was asked for, as the generator's fake joins it.
pub fn joined(command: &str, args: &[&str]) -> String {
    std::iter::once(command)
        .chain(args.iter().copied())
        .collect::<Vec<_>>()
        .join(" ")
}
