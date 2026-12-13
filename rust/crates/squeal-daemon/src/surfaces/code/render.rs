use super::{
    Code, Data, HashMap, Record, Result, Value,
    coverage::Evidence,
    delta::{Entry, Kind},
    number, plural,
};
use std::collections::HashSet;

fn complexity(e: &Entry<'_>, at: Option<&str>, command: &str) -> String {
    let s = e.state;
    let is = at.map(|name| format!("{name} is ")).unwrap_or_default();
    let n = s.value.map(number).unwrap_or_else(|| "null".into());
    let t = s.threshold.map(number).unwrap_or_else(|| "null".into());
    let rule = if s.path.ends_with(".py") {
        "radon rule"
    } else {
        "ESLint rule"
    };
    match e.kind {
        Kind::Fail => format!("FAIL complexity: {is}{n}, over {t} ({rule})"),
        Kind::Pass => format!("PASS complexity: {is}{n}, at or under {t}"),
        Kind::Removed => format!("RESOLVED complexity: {is}no longer in the code"),
        Kind::Edited | Kind::Retry => {
            let before = if e.kind == Kind::Edited {
                format!("; it was already over {t} before it")
            } else {
                format!(", over {t}")
            };
            format!(
                "STILL FAIL complexity: {is}{n} after the edit{before} ({rule}); Squeal stays quiet about it until it is at or under {t}, and {command} code {} shows its count.",
                s.path
            )
        }
    }
}

impl Data<'_> {
    pub fn render(
        &self,
        entries: &[Entry<'_>],
        cmd: &str,
        loaders: Option<&HashMap<String, usize>>,
        next: &mut Record,
        out: &mut Code,
    ) -> Result<()> {
        let what = if entries.iter().any(|e| e.state.measure != "complexity") {
            "code"
        } else {
            "complexity"
        };
        let listed = &entries[..entries.len().min(5)];
        let mut words = Vec::new();
        out.changes = entries.iter().filter(|e| !e.still()).count();
        if out.changes > 0 {
            words.push(plural(out.changes, &format!("{what} change")));
        }
        let still = listed.iter().filter(|e| e.still()).collect::<Vec<_>>();
        if still.iter().any(|e| e.state.measure != "complexity") {
            let n = still
                .iter()
                .map(|e| e.state.id)
                .collect::<HashSet<_>>()
                .len();
            words.push(format!(
                "{} still failing a code check",
                plural(n, "function")
            ));
        } else if !still.is_empty() {
            words.push(format!(
                "{} still over the complexity threshold",
                plural(still.len(), "function")
            ));
        }
        if !words.is_empty() {
            out.title = Some(words.join(" and "));
        }
        let mut seen = HashSet::new();
        for first in listed {
            let s = first.state;
            if !seen.insert(s.id) {
                continue;
            }
            let mut group = listed
                .iter()
                .filter(|e| e.state.id == s.id)
                .collect::<Vec<_>>();
            group.sort_by_key(|e| match e.state.measure.as_str() {
                "complexity" => 0,
                "uncovered" => 1,
                _ => 2,
            });
            let counted = if group.iter().all(|e| e.kind == Kind::Removed) {
                Value::Null
            } else {
                self.counted(s)?
            };
            let name = s.name_at(counted["range"]["startLine"].as_i64());
            let block = group.len() > 1;
            let at = (!block).then_some(name.as_str());
            if block {
                out.lines.push(format!("{name}:"));
            }
            for e in &group {
                let line = if e.state.measure == "complexity" {
                    complexity(e, at, cmd)
                } else {
                    let evidence = Evidence::read(self, e.state, &counted, loaders)?;
                    evidence.line(e, &group, at, cmd, next)
                };
                out.lines
                    .push(if block { format!("- {line}") } else { line });
            }
        }
        let more = entries.iter().skip(5).filter(|e| !e.still()).count();
        if more > 0 {
            out.lines.push(format!(
                "and {} more {what} change{}; {cmd} code --changed lists them.",
                more,
                if more == 1 { "" } else { "s" }
            ));
        }
        Ok(())
    }
}
