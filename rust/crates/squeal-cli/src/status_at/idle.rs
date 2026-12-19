//! A wait is not a request. Only an earlier queued ask for the same change
//! proves omissions, and only the identical default scope proves retry counts.
use super::*;
use queue::Queue;

#[derive(Default)]
pub(super) struct Scope {
    pub wide: bool,
    pub selects: Option<i64>,
    recovery: Option<HashSet<File>>,
}
impl Scope {
    pub fn remember(&mut self, c: &Call, v: &Value) {
        if v["phase"] != "queued"
            || strings(&v["change"]) != c.changed
            || v["named"].as_array().is_none()
        {
            return;
        }
        let named = strings(&v["named"]);
        self.wide |= named.is_empty();
        self.selects = v["selects"].as_i64().or(self.selects);
        if v["allMissing"].as_bool() == Some(false)
            && sorted_unique(named) == sorted_unique(&c.paths)
        {
            self.recovery = Some(
                list(&v["asked"])
                    .iter()
                    .filter_map(File::from_json)
                    .collect(),
            );
        }
    }
}
fn count(files: &[&File], queues: impl Fn(&File) -> Option<bool>) -> Option<i64> {
    files.iter().map(|f| queues(f).map(i64::from)).sum()
}
pub(super) fn report(c: &Call, at: &Queue, now: &Queue) -> Option<Value> {
    let idle = |here: &Queue, there: &Queue| {
        at.side
            .selected
            .union(&now.side.selected)
            .filter(|f| {
                there.side.states.get(*f).is_some_and(known)
                    && here.side.states.get(*f).is_some_and(|s| {
                        s["state"] == "no result"
                            && s["pending"].is_null()
                            && s["notSelected"].is_null()
                    })
            })
            .collect::<Vec<_>>()
    };
    let commit = idle(at, now);
    let current = idle(now, at);
    if commit.is_empty() && current.is_empty() {
        return None;
    }
    let ask = at.scope.recovery.as_ref();
    let queues = object! {
        "commit"=>count(&commit,|f|ask.map(|a|a.contains(f)&&!at.facts.refused.contains_key(f))),
        "now"=>count(&current,|f| if c.paths.iter().any(|p|selects(p,&f.path)){Some(true)}else{ask.map(|a|a.iter().any(|r|r.path==f.path))})
    };
    Some(
        object! {"commit"=>commit.len() as i64,"now"=>current.len() as i64,"command"=>format!("{} --run",c.args.command()),"queues"=>queues},
    )
}
pub(super) fn lines(out: &mut Vec<String>, idle: &Value, at: &str) {
    let cmd = text(&idle["command"]);
    for (side, prefix, there, here) in [
        (
            "commit",
            "",
            "in the working tree".into(),
            format!("at {at}"),
        ),
        (
            "now",
            "now: ",
            format!("at {at}"),
            "in the working tree".into(),
        ),
    ] {
        let Some(n) = idle[side].as_i64().filter(|n| *n > 0) else {
            continue;
        };
        let (s, verb, it) = if n == 1 {
            ("", "has", "it")
        } else {
            ("s", "have", "them")
        };
        let promise = match idle["queues"][side].as_i64() {
            None if n == 1 => "queues it if it selects it".into(),
            None => "queues those of them it selects".into(),
            Some(0) => format!(
                "does not select {}",
                if n == 1 { "it" } else { "any of them" }
            ),
            Some(m) if m >= n => format!("queues {it}"),
            Some(m) => format!("queues {m} of them; it does not select the other {}", n - m),
        };
        out.push(format!("{prefix}{n} test file{s} with a result {there} {verb} none {here}, and none is queued or running there; `{cmd}` {promise}"));
    }
}
