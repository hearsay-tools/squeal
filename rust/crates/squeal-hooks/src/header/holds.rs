use super::{Boundary, Changes, Display, Header, Hold, J, Value};
use squeal_json::object;
use squeal_text::{
    daemon::Daemon,
    decode::{DecodeError, Decoded},
    js,
    js::num,
    words::plural,
    work::holds::unmerged_paths_text,
    zone::time_text,
};
use std::collections::HashSet;

fn pid(p: Option<f64>) -> String {
    p.map(|n| format!(" (pid {})", num(n))).unwrap_or_default()
}
fn start(hold: &Hold, d: &Display) -> J {
    match hold {
        Hold::Merge {
            paths, path_count, ..
        } => {
            let them = if *path_count == 1. { "it" } else { "them" };
            js![
                "git lists ",
                plural(*path_count, "unmerged path"),
                " (",
                unmerged_paths_text(paths, *path_count),
                "). No test runs until git lists none: resolve ",
                them,
                " and `git add` ",
                them,
                ", or abort."
            ]
        }
        Hold::Command(c) => js![
            "`",
            d.command,
            " hold` runs `",
            c.command,
            "`",
            pid(c.pid),
            ". Edits are recorded and not run until it exits, at most until ",
            time_text(c.until, d.zone),
            "; `",
            d.command,
            " start` ends the hold."
        ],
    }
}
fn ended(e: &Value) -> Option<J> {
    match e["cause"].as_str()? {
        "merge" => Some("git lists no unmerged path".into()),
        "command" => {
            let p = match e.get("pid") {
                None | Some(Value::Null) => None,
                Some(Value::Int(n)) => Some(*n as f64),
                Some(Value::Real(n)) => Some(*n),
                _ => return None,
            };
            Some(js![
                "the hold for `",
                e["command"].as_js_str()?,
                "`",
                pid(p),
                " ended"
            ])
        }
        _ => None,
    }
}

impl Header {
    pub fn hold_mark(&self, ids: &[J]) -> Decoded<Value> {
        if ids.len() != self.holds.len() || ids.iter().collect::<HashSet<_>>().len() != ids.len() {
            return Err(DecodeError("expected one distinct id per hold".into()));
        }
        if ids.is_empty() {
            return Ok(Value::Null);
        }
        Ok(Value::Array(
            ids.iter()
                .zip(&self.holds)
                .map(|(id, h)| {
                    let e = match h {
                        Hold::Merge { .. } => object! {"cause"=>"merge"},
                        Hold::Command(c) => {
                            object! {"cause"=>"command","command"=>&c.command,"pid"=>c.pid}
                        }
                    };
                    object! {"id"=>id,"ended"=>e}
                })
                .collect(),
        ))
    }

    fn remaining(&self) -> J {
        let Some(first) = self.holds.first() else {
            return ".".into();
        };
        let name = match first {
            Hold::Merge { .. } => J::from("for the unresolved merge"),
            Hold::Command(c) => js!["for `", c.command, "`", pid(c.pid)],
        };
        let more = if self.holds.len() > 1 {
            format!(
                " and {}",
                plural((self.holds.len() - 1) as f64, "more hold")
            )
        } else {
            String::new()
        };
        js!["; still on hold ", name, more, "."]
    }
    pub(super) fn hold_changes(
        &self,
        d: &Display,
        b: &Boundary,
        out: &mut Changes,
    ) -> Decoded<bool> {
        if !matches!(self.daemon, Some(Daemon::Alive(_))) {
            return Ok(false);
        }
        let mark = self.hold_mark(b.hold_ids)?;
        let ids: HashSet<_> = b.hold_ids.iter().collect();
        let mut told = HashSet::new();
        let mut ends = vec![];
        for prior in b.prior_holds.as_array().into_iter().flatten() {
            if let (Some(id), Some(text)) = (prior["id"].as_js_str(), ended(&prior["ended"])) {
                told.insert(id);
                if !ids.contains(id) {
                    ends.push(text)
                }
            }
        }
        let rev = self.revision();
        for (i, text) in ends.iter().enumerate() {
            let line = if self.holds.is_empty() && i + 1 == ends.len() {
                let running = if b.running == 0 {
                    String::new()
                } else {
                    format!(", {} running", b.running)
                };
                js![
                    "SQUEAL · validating again at revision ",
                    rev,
                    ": ",
                    text,
                    "; ",
                    plural(b.queued as f64, "test file"),
                    " queued",
                    running,
                    "."
                ]
            } else {
                js![
                    "SQUEAL · a hold ended at revision ",
                    rev,
                    ": ",
                    text,
                    self.remaining()
                ]
            };
            out.hold_lines.push(line);
        }
        let mut merge = false;
        for (id, h) in b.hold_ids.iter().zip(&self.holds) {
            if told.contains(id) {
                continue;
            }
            merge |= matches!(h, Hold::Merge { .. });
            out.hold_lines.push(js![
                "SQUEAL · validation on hold at revision ",
                rev,
                ": ",
                start(h, d)
            ]);
        }
        if !out.hold_lines.is_empty() {
            out.holds = Some(mark)
        }
        Ok(merge)
    }
}
