//! Keep one provider warm, but settle its observed reads before any result lookup.
use super::*;
use LintRefresh::{Instance, Thread};
use held::Seen;
use state::{config, install};

#[derive(Default)]
pub(super) struct Session {
    pub open: bool,
    pub snapshot: Option<LintSnapshot>,
    pub installed: String,
    pub feed: Set,
    pub seeded: Set,
    pub read_by_lint: Set,
    pub stuck: Set,
    pub settled: HashMap<Id, Option<String>>,
    /// What the tool only looked up in the last call. No key names it.
    pub asked: HashSet<String>,
    /// The calls in a row whose input was written meanwhile, and is as before.
    pub written: u32,
    last_moving: Vec<Moving>,
    due: Option<LintRefresh>,
    off: Option<(i64, String)>,
    timeouts: u8,
    hung: Option<(i64, String)>,
}
#[derive(PartialEq)]
struct Moving {
    id: Id,
    blob: Option<String>,
    held: Option<LintHeld>,
    walked: Option<String>,
}
impl Round<'_> {
    pub fn may_turn_on(&self, since: i64) -> bool {
        self.source
            .after(since)
            .any(|p| config(self.o.tool, p) || install(p) || Path::new(p).ends_with("package.json"))
    }
    pub fn turn_off(&mut self, p: &mut dyn LintProvider, why: String) -> Result<()> {
        p.close();
        *self.session = Session {
            off: Some((self.source.revision, why.clone())),
            ..Default::default()
        };
        self.report.off = Some(why.clone());
        let mut batch = LintBatch::default();
        self.records.off(&mut batch, self.o.tool, Some(&why));
        self.store.commit(batch)
    }
    pub fn ready(&mut self, p: &mut dyn LintProvider) -> Result<bool> {
        if let Some((rev, why)) = &self.session.off
            && !self.may_turn_on(*rev)
        {
            self.report.off = Some(why.clone());
            return Ok(false);
        }
        if let Some((rev, why)) = &self.session.hung
            && !self.may_turn_on(*rev)
        {
            self.load_timeout(why.clone())?;
            return Ok(false);
        }
        if self.session.hung.take().is_some() {
            self.session.timeouts = 0;
        }
        match self.settle(p) {
            Ok(ready) => {
                let mut batch = LintBatch::default();
                self.records.off(&mut batch, self.o.tool, None);
                self.commit(batch, &[])?;
                self.session.timeouts = 0;
                Ok(ready)
            }
            // open/refresh have only LintOff on the provider boundary. The bridge
            // uses the ThreadTimeout reason for these transient load failures.
            Err(e) if e.off.starts_with(source::INPUT_ERROR) => {
                self.unavailable(p, e.off)?;
                Ok(false)
            }
            Err(e) if e.off.starts_with("timed out after ") => {
                p.close();
                *self.session = Session {
                    timeouts: self.session.timeouts + 1,
                    ..Default::default()
                };
                self.load_timeout(e.off)?;
                Ok(false)
            }
            Err(e) => {
                self.turn_off(p, e.off)?;
                Ok(false)
            }
        }
    }
    fn settle(&mut self, p: &mut dyn LintProvider) -> std::result::Result<bool, LintOff> {
        let opened = !self.session.open;
        if p.prepare_configs(&self.source.files) && !opened {
            self.session.due = Some(Thread);
        }
        let mut s = if opened {
            self.store.attach(p);
            self.session.open = true;
            self.session.off = None;
            p.open(self.o.format)?;
            let mut s = p.refresh(LintRefresh::None)?;
            self.session.installed = self.source.installed.clone();
            self.seed(&s)?;
            self.extend(&mut s);
            s
        } else {
            self.session.snapshot.take().unwrap()
        };
        let mut before = HashMap::new();
        for round in 0..=3 {
            let seen = self.look(&s)?;
            // One fresh load can retire a deleted dependency. A fresh worker
            // still holding missing bytes cannot settle by retrying them.
            if (opened || round > 0)
                && let Some(&id) = seen
                    .renew
                    .iter()
                    .find(|&&id| self.blob(self.paths.name(id)).is_none())
            {
                return Err(source::unavailable(self.paths.name(id)));
            }
            let kept = seen
                .loaded
                .iter()
                .any(|&id| before.get(&id) == s.environment.held.get(self.paths.name(id)));
            let level = if kept || !seen.others.is_disjoint(&self.session.stuck) {
                Some(Thread)
            } else {
                self.level(&s, &seen, !opened && round == 0)
            };
            let Some(level) = level else {
                self.session.last_moving.clear();
                self.session.snapshot = Some(s);
                self.prove()?;
                return Ok(true);
            };
            if round == 3 {
                self.session.due = Some(level);
                self.moving(&s, seen);
                self.session.snapshot = Some(s);
                self.wake(1000);
                return Ok(false);
            }
            before.clear();
            if level != Thread {
                for id in seen.loaded {
                    before.insert(id, s.environment.held[self.paths.name(id)].clone());
                }
            }
            s = p.refresh(level)?;
            self.session.due = None;
            if level != LintRefresh::None {
                self.session.seeded.clear();
            }
            if level == Thread {
                self.session.stuck.clear();
                self.session.read_by_lint.clear();
                self.session.installed = self.source.installed.clone();
            }
            self.extend(&mut s);
        }
        unreachable!()
    }
    fn seed(&mut self, s: &LintSnapshot) -> std::result::Result<(), LintOff> {
        let Some(files) = self.records.inputs.clone() else {
            return Ok(());
        };
        if self.changed.iter().any(|&id| {
            let p = self.paths.name(id);
            config(self.o.tool, p) || install(p)
        }) {
            return Ok(());
        }
        for (p, b) in &files {
            self.read_unlisted(p)?;
            if self.blob(p) != b.as_deref() {
                return Ok(());
            }
        }
        for (p, _) in files {
            if !s.declaration.config_files.contains(&p) {
                self.session.seeded.insert(self.paths.intern(&p));
            }
        }
        Ok(())
    }
    fn level(&self, s: &LintSnapshot, seen: &Seen, revisions: bool) -> Option<LintRefresh> {
        if !seen.renew.is_empty() {
            return Some(Thread);
        }
        let mut level = self.session.due;
        for &id in seen
            .loaded
            .iter()
            .chain(self.changed.iter().filter(|_| revisions))
        {
            let p = self.paths.name(id);
            if install(p) {
                return Some(Thread);
            }
            if config(self.o.tool, p) || s.declaration.config_files.iter().any(|c| c == p) {
                if level != Some(Thread) {
                    level = Some(Instance);
                }
            } else if s.environment.closure.iter().any(|c| c == p) {
                return Some(Thread);
            } else if lint::MODULE_EXTENSIONS.contains(&lint::extname(p)) {
                level.get_or_insert(LintRefresh::None);
            }
        }
        if seen.lookups || !seen.walked.is_empty() {
            level.get_or_insert(LintRefresh::None);
        }
        level
    }
    fn moving(&mut self, s: &LintSnapshot, seen: Seen) {
        let mut ids = seen.renew;
        ids.extend(seen.loaded);
        ids.extend(seen.others);
        ids.extend(seen.walked);
        let moving = self
            .paths
            .sorted(&ids)
            .into_iter()
            .map(|id| {
                let p = self.paths.name(id);
                Moving {
                    id,
                    blob: self.blob(p).map(str::to_owned),
                    held: s.environment.held.get(p).cloned(),
                    walked: s.environment.walked.get(p).cloned(),
                }
            })
            .collect::<Vec<_>>();
        if moving == self.session.last_moving {
            for m in &moving {
                self.session.settled.insert(m.id, m.blob.clone());
            }
        }
        self.session.last_moving = moving;
    }
    fn load_timeout(&mut self, why: String) -> Result<()> {
        self.read_states(true)?;
        let hung = self.session.timeouts >= 2;
        if hung {
            self.session.hung = Some((self.source.revision, why.clone()));
            self.report.failed = Some(why.clone());
        } else {
            self.wake(1000);
        }
        let config = self
            .changed
            .iter()
            .any(|&id| config(self.o.tool, self.paths.name(id)));
        let mut batch = LintBatch::default();
        self.records.off(&mut batch, self.o.tool, None);
        let mut writes = vec![];
        for (&id, s) in &self.states {
            if hung || (!s.stale && matches!(s.outcome, LintOutcome::Pass | LintOutcome::Fail)) {
                writes.push(self.moved(id, hung.then(|| why.clone())));
                if !hung && config {
                    self.records.quiet.insert(id);
                }
            } else if config && s.outcome == LintOutcome::Pending {
                self.records.quiet.insert(id);
            }
        }
        batch.states(writes);
        if hung {
            self.records.failed(&mut batch, &why);
            if let Some((rev, _)) = &self.records.cursor {
                batch.set(
                    &self.records.key("cursor"),
                    to_string(&object! {"revision"=>*rev,"environment"=>""}),
                );
            }
        } else if config {
            self.records
                .write_paths(&mut batch, self.paths, "quiet", &self.records.quiet);
        }
        self.store.commit(batch)
    }
}
