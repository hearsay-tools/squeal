//! Compare each use, not just the most recent read. Never publish when a key
//! describes different bytes from the ones used by a rule or the program.
use super::*;

fn held_at(h: &LintHeld, blob: Option<&str>) -> bool {
    !h.unobserved
        && h.typescript.as_deref().is_none_or(|b| Some(b) == blob)
        && h.others.iter().all(|b| Some(b.as_str()) == blob)
}
#[derive(Default)]
pub(super) struct Seen {
    pub loaded: Set,
    pub renew: Set,
    pub others: Set,
    pub walked: Set,
    pub lookups: bool,
}
impl Round<'_> {
    /// Include observed reads outside the program segment in every key.
    pub fn extend(&mut self, s: &mut LintSnapshot) {
        let env = &mut s.environment;
        let program: HashSet<_> = env.program.iter().collect();
        let mut closure = env.closure.clone();
        for (p, h) in &env.held {
            if under_modules(p) || s.declaration.config_files.contains(p) {
                continue;
            }
            let in_program = program.contains(p);
            if in_program && h.others.is_empty() && !h.unobserved {
                continue;
            }
            let listed = self.listed.contains_key(&self.paths.intern(p));
            if !self.records.whole.is_empty()
                && (in_program || listed && holds_blob(p, &self.records.extensions))
            {
                continue;
            }
            closure.push(p.clone());
        }
        closure.extend(
            self.session
                .seeded
                .iter()
                .map(|&id| self.paths.name(id).to_owned()),
        );
        env.closure = sorted_unique(closure);
    }
    pub fn read_unlisted(&mut self, p: &str) {
        let id = self.paths.intern(p);
        if !self.listed.contains_key(&id)
            && !under_modules(p)
            && !self.outside.contains_key(&id)
            && let Ok(b) = fs::read(self.o.root.join(p))
        {
            self.outside.insert(id, blob_hash(&b, self.o.format));
        }
    }
    pub fn look(&mut self, s: &LintSnapshot) -> Seen {
        let env = &s.environment;
        self.outside.clear();
        let closure: HashSet<_> = s
            .declaration
            .config_files
            .iter()
            .chain(&env.closure)
            .collect();
        let program: HashSet<_> = env.program.iter().collect();
        for p in s
            .declaration
            .config_files
            .iter()
            .chain(&env.closure)
            .chain(&env.program)
            .chain(env.held.keys())
            .chain(env.walked.keys())
        {
            self.read_unlisted(p);
        }
        let mut seen = Seen::default();
        for (p, h) in &env.held {
            let id = self.paths.ids[p.as_str()];
            let blob = self.blob(p);
            if under_modules(p) || h.unobserved || held_at(h, blob) || self.settled(id, blob) {
                continue;
            }
            let ts = h.typescript.as_deref().is_some_and(|b| Some(b) != blob);
            if blob.is_none() {
                seen.renew.insert(id);
            } else if closure.contains(p) {
                seen.loaded.insert(id);
            } else if ts && !program.contains(p) {
                seen.renew.insert(id);
            } else if ts && h.others.iter().all(|b| Some(b.as_str()) == blob) {
                self.session.feed.insert(id);
            } else {
                seen.others.insert(id);
            }
        }
        for (p, b) in &env.walked {
            let id = self.paths.ids[p.as_str()];
            if !under_modules(p) && self.blob(p) != Some(b) && !self.settled(id, self.blob(p)) {
                seen.walked.insert(id);
            }
        }
        seen.lookups = env
            .lookups
            .iter()
            .any(|(p, r)| state::lookup_moved(&self.o.root.join(p), r, self.o.format));
        seen
    }
    fn settled(&self, id: Id, blob: Option<&str>) -> bool {
        self.session
            .settled
            .get(&id)
            .is_some_and(|b| b.as_deref() == blob)
    }
    pub fn observe(&mut self, keys: &Keys, env: LintEnvironment, misses: &[Id]) -> Observed {
        let mut s = self.session.snapshot.take().unwrap();
        s.environment = env;
        self.extend(&mut s);
        let env = &s.environment;
        let before: HashSet<_> = keys.basis.closure.iter().collect();
        let after: HashSet<_> = env.closure.iter().collect();
        if !before.is_subset(&after) {
            self.session.read_by_lint.clear();
        }
        for p in after.difference(&before) {
            self.session.read_by_lint.insert(self.paths.intern(p));
        }
        let mut out = Observed {
            closure: !after.is_subset(&before),
            program: env.program.iter().any(|p| !keys.holds(self, p)),
            ..Default::default()
        };
        for (p, h) in &env.held {
            if under_modules(p) {
                continue;
            }
            let id = self.paths.intern(p);
            let blob = self.blob(p);
            if held_at(h, blob) {
                continue;
            }
            let closure = before.contains(p) || keys.basis.config_files.contains(p);
            let segment = keys.holds(self, p);
            let why = if h.unobserved {
                Some(format!("ESLint read {p} in a way the worker cannot hash"))
            } else if self.settled(id, blob) {
                Some(format!("ESLint reads {p} at other bytes than its blob"))
            } else {
                None
            };
            let stuck = h.others.iter().any(|b| Some(b.as_str()) != blob);
            for &m in misses {
                if !closure && m != id && !(segment && keys.whole(m)) {
                    continue;
                }
                if let Some(reason) = &why {
                    out.unknown.insert(m, reason.clone());
                } else {
                    out.spoiled.insert(m);
                    if stuck {
                        self.session.stuck.insert(id);
                    }
                }
            }
        }
        out.spoiled.retain(|p| !out.unknown.contains_key(p));
        // oxlint import rules resolve files on disk without reporting a program.
        if env.program.is_empty()
            && misses.iter().any(|&p| keys.whole(p))
            && keys.segment_moved(self)
        {
            out.spoiled
                .extend(misses.iter().filter(|&&p| keys.whole(p)));
        }
        self.session.snapshot = Some(s);
        out
    }
}
#[derive(Default)]
pub(super) struct Observed {
    pub closure: bool,
    pub program: bool,
    pub spoiled: Set,
    pub unknown: HashMap<Id, String>,
}
