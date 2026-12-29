use super::{Boundary, Changes, Display, Header, Hold, J, Value};
use squeal_json::object;
use squeal_text::{
    daemon::Daemon,
    decode::{DecodeError, Decoded},
    js,
    js::num,
    words::plural,
    work::holds::{settings_hint, settings_text, unmerged_paths_text},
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
        Hold::Settings {
            reason,
            partial: true,
        } => js![reason, "."],
        Hold::Settings { reason, .. } => js![
            settings_text(reason),
            ". Edits are recorded and not run until it loads; ",
            settings_hint(d.command)
        ],
    }
}
fn ended(e: &Value) -> Option<J> {
    match e["cause"].as_str()? {
        "merge" => Some("git lists no unmerged path".into()),
        "settings" => Some("squeal.config.json loads".into()),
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
/// The mark of a hold for settings that did not load.
fn settings(mark: &Value) -> bool {
    mark["ended"]["cause"] == "settings"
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
                        Hold::Settings { partial: true, .. } => {
                            object! {"cause"=>"settings","partial"=>true}
                        }
                        Hold::Settings { .. } => object! {"cause"=>"settings"},
                        Hold::Command(c) => {
                            object! {"cause"=>"command","command"=>&c.command,"pid"=>c.pid}
                        }
                    };
                    object! {"id"=>id,"ended"=>e}
                })
                .collect(),
        ))
    }

    /// Its hold names the reason, so nothing else repeats it.
    pub(super) fn settings_held(&self) -> bool {
        let mut holds = self.holds.iter();
        holds.any(|h| matches!(h, Hold::Settings { partial: false, .. }))
    }

    /// A fallback for a single group never suspends Stop or late notices.
    pub fn worktree_held(&self) -> bool {
        self.holds
            .iter()
            .any(|h| !matches!(h, Hold::Settings { partial: true, .. }))
    }

    fn remaining(&self) -> J {
        let Some(first) = self.holds.first() else {
            return ".".into();
        };
        let name = match first {
            Hold::Merge { .. } => J::from("for the unresolved merge"),
            Hold::Settings { .. } => "until squeal.config.json loads".into(),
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
        // The hook reads settings itself. Only an engine that answers can
        // confirm command holds or the end of a merge.
        let (alive, starting) = match &self.daemon {
            Some(Daemon::Alive(_)) => (true, false),
            Some(Daemon::Down(d)) => (false, d.starting_since.is_some()),
            None => (false, false),
        };
        if !alive && !starting {
            return Ok(false);
        }
        // The live engine commits a merge hold in the pass that prevents
        // it from answering with a listing. Say that hold from the record,
        // but only a new publication can say validation has resumed.
        let engine = alive && !b.alone;
        let merge = alive && self.holds.iter().any(|h| matches!(h, Hold::Merge { .. }));
        let recorded = |h: &Value| settings(h) || merge && h["ended"]["cause"] == "merge";
        let mut mark = self.hold_mark(b.hold_ids)?;
        if !engine {
            let kept = b.prior_holds.as_array().into_iter().flatten();
            let now = mark.as_array().into_iter().flatten();
            let marks: Vec<_> = kept
                .filter(|h| !recorded(h))
                .chain(now.filter(|h| recorded(h)))
                .cloned()
                .collect();
            mark = if marks.is_empty() {
                Value::Null
            } else {
                Value::Array(marks)
            };
        }
        let ids: HashSet<_> = b.hold_ids.iter().collect();
        let mut told = HashSet::new();
        let mut ends = vec![];
        for prior in b.prior_holds.as_array().into_iter().flatten() {
            if !engine && !recorded(prior) {
                continue;
            }
            if let (Some(id), Some(text)) = (prior["id"].as_js_str(), ended(&prior["ended"])) {
                told.insert(id);
                // Another reason is not the end of this hold.
                let unloaded = settings(prior)
                    && self
                        .holds
                        .iter()
                        .any(|h| matches!(h, Hold::Settings { .. }));
                if !ids.contains(id) && !unloaded {
                    if prior["ended"]["partial"] == Value::Bool(true) {
                        out.hold_lines.push(
                            "SQUEAL · the manual fallback for squeal.config.json ended.".into(),
                        );
                    } else {
                        ends.push(text)
                    }
                }
            }
        }
        let rev = self.revision();
        for (i, text) in ends.iter().enumerate() {
            let line = if !engine && !self.worktree_held() {
                js![
                    "SQUEAL · validating again at revision ",
                    rev,
                    ": ",
                    text,
                    ", so edits run their tests again."
                ]
            } else if !self.worktree_held() && i + 1 == ends.len() {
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
        let mut now = false;
        for (id, h) in b.hold_ids.iter().zip(&self.holds) {
            let can_tell = engine
                || matches!(h, Hold::Settings { .. })
                || merge && matches!(h, Hold::Merge { .. });
            if told.contains(id) || !can_tell {
                continue;
            }
            if matches!(h, Hold::Settings { partial: true, .. }) {
                out.hold_lines.push(js!["SQUEAL · ", start(h, d)]);
                continue;
            }
            now |= matches!(h, Hold::Merge { .. } | Hold::Settings { .. });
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
        Ok(now)
    }
}
