use super::{Code, Complexity, Data, Read, Record, Result, Value, files::kib, plural, to_string};
use squeal_json::object;

fn at(v: &Value) -> i64 {
    if v["revision"].as_i64().is_none() {
        return 0;
    }
    v["at"].as_i64().unwrap_or(0)
}
impl Data<'_> {
    pub fn recount_at(&self) -> i64 {
        at(&self.recount).max(at(&self.crap))
    }
    pub fn summaries(
        &self,
        read: Read<'_>,
        seeded: i64,
        next: &mut Record,
        out: &mut Code,
    ) -> bool {
        let cmd = read.command;
        let n = plural(self.count("complexity"), "function");
        if at(&self.recount) > seeded
            && let Some(t) = self.recount["threshold"].as_i64()
        {
            let line = match self.recount["reason"].as_str() {
                Some("first") => Some(format!("Complexity counted: {n} over {t}")),
                Some("threshold") => Some(format!("Complexity threshold is now {t}: {n} over")),
                Some("include") => Some(format!(
                    "Complexity counted again, the included files changed: {n} over {t}"
                )),
                Some("counter") => Some(format!(
                    "Complexity counted again by a new counter: {n} over {t}"
                )),
                _ => None,
            };
            if let Some(line) = line {
                out.side_notes.push(
                    if self.recount["reason"] == "threshold" {
                        "complexity threshold changed"
                    } else {
                        "complexity counted"
                    }
                    .into(),
                );
                out.lines.push(format!("{line}; {cmd} code lists them."));
            }
        }
        if at(&self.crap) > seeded {
            out.side_notes.push("CRAP threshold changed".into());
            out.lines.push(format!(
                "CRAP threshold is now {}: {} over; {cmd} code lists them.",
                to_string(&self.crap["threshold"]),
                plural(self.count("crap"), "function")
            ));
        }
        if at(&self.change) > seeded
            && let Some(off) = self.change["off"].as_array()
        {
            let mut parts = Vec::new();
            out.side_notes.push("coverage checks changed".into());
            if off.iter().any(|v| v == &"crap") {
                parts.push("CRAP off (crap.enabled)".into());
            }
            if off.iter().any(|v| v == &"uncovered") {
                parts.push("untested off (coverage.untested)".into());
            }
            if let Some(n) = self.change["excluded"].as_i64()
                && n > 0
            {
                parts.push(format!(
                    "{} no longer checked (coverage.exclude)",
                    plural(n as usize, "file")
                ));
            }
            out.lines
                .push(format!("Coverage checks changed: {}.", parts.join("; ")));
        }
        if out.lines.is_empty() {
            return false;
        }
        self.seed(next, read.at.max(self.recount_at()).max(at(&self.change)));
        true
    }
    fn told(&self, policy: Complexity, next: &Record) -> (Value, String) {
        let over = self
            .states
            .iter()
            .filter(|s| s.failing() && next.views.get(&s.slot()).is_some_and(|v| v.told != "count"))
            .collect::<Vec<_>>();
        if over.is_empty() {
            return (Value::Null, String::new());
        }
        let count = |m: &str| over.iter().filter(|s| s.measure == m).count();
        let mut told = squeal_json::Object::new();
        let mut parts = vec![];
        let mut part = |n: usize, what: String| {
            if n > 0 {
                let qty = if parts.is_empty() {
                    plural(n, "function")
                } else {
                    n.to_string()
                };
                parts.push(format!("{qty} {what}"));
            }
        };
        let n = count("complexity");
        told.insert("count", Value::from(n as i64));
        told.insert("threshold", Value::from(policy.threshold));
        part(n, format!("over {}", policy.threshold));
        if let Some(t) = over
            .iter()
            .find(|s| s.measure == "crap")
            .and_then(|s| s.threshold)
        {
            let n = count("crap");
            told.insert("crap", object! {"count"=>n as i64,"threshold"=>t});
            part(n, format!("over CRAP {t}"));
        }
        let n = count("uncovered");
        if n > 0 {
            told.insert("uncovered", Value::from(n as i64));
            part(n, "untested".into());
        }
        let last = parts.pop().unwrap_or_default();
        let words = if parts.is_empty() {
            last
        } else {
            format!("{} and {last},", parts.join(", "))
        };
        (
            Value::from(told),
            format!("{words} that this session was told about"),
        )
    }
    pub fn standing(
        &self,
        read: Read<'_>,
        policy: Complexity,
        next: &mut Record,
    ) -> Result<Option<String>> {
        let (told, over) = self.told(policy, next);
        let mut changed = self.unjudged(read, false)?;
        if told.is_null() && changed.is_empty() {
            next.marks.remove("sentSummary");
            return Ok(None);
        }
        changed.sort_by(|a, b| a.path.encode_utf16().cmp(b.path.encode_utf16()));
        let files = changed
            .iter()
            .map(|f| {
                (
                    &f.path,
                    if f.size.is_some() {
                        format!("over {}", policy.max_file_bytes)
                    } else {
                        "could not count".to_owned()
                    },
                )
            })
            .collect::<Vec<_>>();
        let signature = to_string(&object! {"told"=>told,"files"=>files});
        if next.marks.get("sentSummary") == Some(&signature) {
            return Ok(None);
        }
        next.marks.insert("sentSummary", signature);
        let mut parts = Vec::new();
        if !over.is_empty() {
            parts.push(over);
        }
        if !changed.is_empty() {
            changed.sort_by_key(|f| std::cmp::Reverse(f.revision));
            let n = changed.len();
            let mut names = changed
                .iter()
                .take(3)
                .map(|f| {
                    let reason = match f.size {
                        Some(bytes) => format!(
                            "{}, over the {} limit of complexity.maxFileBytes",
                            kib(bytes),
                            kib(policy.max_file_bytes)
                        ),
                        None => "could not count".into(),
                    };
                    format!("{} ({reason})", f.path)
                })
                .collect::<Vec<_>>();
            let last = if n > 3 {
                format!("{} more", n - 3)
            } else {
                names.pop().unwrap()
            };
            let list = if names.is_empty() {
                last
            } else {
                format!("{} and {last}", names.join(", "))
            };
            parts.push(format!(
                "{} this session changed {} not judged: {list}",
                plural(n, "file"),
                if n == 1 { "is" } else { "are" }
            ));
        }
        Ok(Some(format!(
            "Code: {}; {} code --told lists them.",
            parts.join("; "),
            read.command
        )))
    }
}
