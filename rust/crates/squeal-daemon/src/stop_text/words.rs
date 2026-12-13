use super::*;
use squeal_hooks::header::Failure;
use squeal_hooks::news::Validity;
use squeal_text::js::num;

/// The Stop reason lists ten, independently of the news and status limits.
#[derive(Default)]
pub(super) struct Names {
    shown: Vec<J>,
    n: usize,
}

impl Names {
    pub fn add(&mut self, name: impl FnOnce() -> J) {
        self.add_up_to(10, name);
    }
    pub fn add_up_to(&mut self, limit: usize, name: impl FnOnce() -> J) {
        if self.n < limit {
            self.shown.push(name());
        }
        self.n += 1;
    }
    pub fn empty(&self) -> bool {
        self.n == 0
    }
    pub fn verb<'a>(&self, one: &'a str, many: &'a str) -> &'a str {
        if self.n == 1 { one } else { many }
    }
    pub fn count(&self, noun: &str) -> String {
        plural(self.n as f64, noun)
    }
    pub fn listed(&self) -> J {
        let mut text = js::join(&self.shown, ", ");
        let more = self.n - self.shown.len();
        if more > 0 {
            text.push_str(&format!(" and {more} more"));
        }
        text
    }
}

pub(super) fn known(revision: u64, failures: &[Failure]) -> Result<J> {
    let mut current = Names::default();
    let mut pending = Names::default();
    let mut unrun = Names::default();
    for f in failures {
        let earlier = || {
            js![
                format_check(&f.check),
                " (failed at revision ",
                num(f.observed_at),
                ")"
            ]
        };
        match f.validity {
            Validity::Current => current.add(|| format_check(&f.check)),
            Validity::Pending => pending.add(earlier),
            Validity::Unknown | Validity::Stale => unrun.add(earlier),
        }
    }
    if current.empty() {
        return Err(Error::InvalidQuery);
    }
    let mut text = js![
        "Squeal policy stop.blockOnKnownFailures is on and ",
        current.count("known failure"),
        current.verb(" exists", " exist"),
        format!(" at revision {revision}: "),
        current.listed(),
        "."
    ];
    if !pending.empty() {
        text.push_js(&js![
            " ",
            pending.count("check"),
            " last failed at an earlier revision and ",
            pending.verb("its re-run", "their re-runs"),
            format!(" at revision {revision} "),
            pending.verb("is", "are"),
            " pending: ",
            pending.listed(),
            "."
        ]);
    }
    if !unrun.empty() {
        text.push_js(&js![
            " ",
            unrun.count("check"),
            " last failed at an earlier revision and ",
            unrun.verb("has", "have"),
            " no result for the current files: ",
            unrun.listed(),
            "."
        ]);
    }
    Ok(text)
}

pub(super) fn policy(group: &str) -> String {
    if group == "slow" {
        "Squeal policy stop.requireSlowSuite is on".into()
    } else {
        format!("Squeal policy checks puts the {group} group at stop")
    }
}

pub(super) fn ran(group: &str) -> String {
    if group == "slow" {
        "the slow tier".into()
    } else {
        format!("the {group} group")
    }
}

pub(super) fn run(group: &str, command: &J) -> J {
    js!["`", stop::run_command(command, group), "`"]
}

pub(super) fn and(items: &[J]) -> J {
    match items {
        [.., last] if items.len() > 1 => {
            js![js::join(&items[..items.len() - 1], ", "), " and ", last]
        }
        _ => js::join(items, ""),
    }
}

pub(super) fn last_hold(groups: &[&str], command: &J) -> J {
    let names: Vec<_> = groups.iter().map(|g| J::from(ran(g))).collect();
    let runs: Vec<_> = groups.iter().map(|g| run(g, command)).collect();
    js![
        "This is Stop's last hold this turn: no later Stop in it waits for ",
        and(&names),
        ", and ",
        and(&runs),
        if groups.len() == 1 {
            " runs it and waits for its results."
        } else {
            " run them and wait for their results."
        }
    ]
}
