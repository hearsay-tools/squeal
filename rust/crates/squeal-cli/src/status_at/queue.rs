//! A call's queue is fixed at admission. Waits re-read the pinned registration,
//! never resubmit a run, and look up only the keys in the last inventory.
use super::*;
use crate::run::live::Live;
use std::io;

#[derive(Default)]
pub(super) struct Queue {
    pub side: Side,
    pub scope: idle::Scope,
    pub facts: inputs::Facts,
    pub changed: Option<CheckoutChange>,
    pub files: HashSet<File>,
    pub began: HashSet<File>,
    pub late: bool,
    pub problem: Option<String>,
    pub revision: Option<i64>,
    pub live: Option<Live>,
    pub tree: Option<String>,
    pub setup: Option<String>,
    pub asked: HashSet<File>,
}
fn pending(v: &Value) -> bool {
    v["pending"].as_str().is_some()
}
fn file(v: &Value) -> File {
    File::new(text(&v["project"]), text(&v["path"]))
}
// Peers may close a socket without a reply under load. Retry only reads
// on the same registration, never wake, refresh, registration or enqueue.
pub(super) fn observe(
    live: &Live,
    mut read: impl FnMut() -> io::Result<Value>,
) -> io::Result<Value> {
    for _ in 0..2 {
        match read() {
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::UnexpectedEof
                        | io::ErrorKind::ConnectionReset
                        | io::ErrorKind::WouldBlock
                ) || e.to_string() == "the inventory changed during selection" =>
            {
                live.pause()?
            }
            result => return result,
        }
    }
    read()
}
impl Queue {
    pub fn read(&mut self, call: &Call, refresh: bool) -> io::Result<()> {
        let Some(live) = &self.live else {
            return Ok(());
        };
        let mut refresh = refresh;
        let mut inventory = || observe(live, || live.inventory(std::mem::take(&mut refresh)));
        let mut v = inventory()?;
        while v["files"].as_array().is_none() {
            let obs = &v["observation"];
            // A re-key may withdraw the projection while a runner is busy.
            // Retain a phase only, never turn a withdrawn key into a pass.
            if obs["running"].as_bool() == Some(true)
                && self.revision == obs["revision"].as_i64()
                && !self.files.is_empty()
                && let Ok(cut) = live.snapshot(false, true)
                && cut["observation"]["revision"] == obs["revision"]
            {
                for row in list(&cut["files"]) {
                    if let Some(state) = self.side.states.get_mut(&file(row))
                        && !known(state)
                        && matches!(row["phase"].as_str(), Some("running" | "queued"))
                    {
                        set(state, "pending", row["phase"].clone());
                    }
                }
            }
            if obs["running"].as_bool() == Some(true)
                && self.revision == obs["revision"].as_i64()
                && self.running()
            {
                return Ok(());
            }
            if obs["held"].as_bool() == Some(true)
                || obs["conflict"].as_bool() == Some(true)
                || obs["problem"].as_bool() == Some(true)
            {
                return Err(io::Error::other(format!(
                    "daemon not ready: {}",
                    text(&obs["problem"])
                )));
            }
            live.pause()?;
            v = inventory()?;
        }
        let rev = v["observation"]["revision"]
            .as_i64()
            .ok_or(io::ErrorKind::InvalidData)?;
        let mut side = Side::default();
        for row in list(&v["files"]) {
            let f = file(row);
            let mut s = if row["key"].as_str().is_none() {
                undetermined(if self.tree.is_some() {
                    "its commit daemon could not key it"
                } else {
                    "no runner keyed it"
                })
            } else {
                object! {"state"=>"no result","key"=>row["key"].clone()}
            };
            if matches!(row["phase"].as_str(), Some("running" | "queued")) {
                set(&mut s, "pending", row["phase"].clone());
            }
            side.states.insert(f, s);
        }
        let id = self.tree.as_deref().map(layout::worktree_id_of_real_path);
        side.results(call, id.as_deref())
            .map_err(io::Error::other)?;
        if self.revision == Some(rev)
            && self.side.states.len() == side.states.len()
            && side.states.keys().all(|f| {
                self.side
                    .states
                    .get(f)
                    .is_some_and(|s| s["key"] == side.states[f]["key"])
            })
        {
            side.selected = std::mem::take(&mut self.side.selected);
            side.affected = std::mem::take(&mut self.side.affected);
            side.readers = std::mem::take(&mut self.side.readers);
        } else {
            for f in side.states.keys() {
                if call.paths.is_empty() || call.paths.iter().any(|p| selects(p, &f.path)) {
                    side.selected.insert(f.clone());
                }
            }
            for path in sorted_unique(call.paths.iter().chain(&call.changed)) {
                let named = call.paths.contains(&path);
                let changed = call.changed.contains(&path);
                if side.states.keys().any(|f| f.path == path) {
                    if changed {
                        side.affected
                            .extend(side.states.keys().filter(|f| f.path == path).cloned());
                    }
                    continue;
                }
                let reply = observe(live, || live.checkpoint(Some(&path), false))?;
                if reply["revision"] != rev {
                    return Err(io::Error::other("revision changed during selection"));
                }
                let tests = strings(&reply["tests"]);
                for f in side
                    .states
                    .keys()
                    .filter(|f| f.path == path || tests.contains(&f.path))
                {
                    if named {
                        side.selected.insert(f.clone());
                        side.readers.insert(path.clone());
                    }
                    if changed {
                        side.affected.insert(f.clone());
                    }
                }
            }
        }
        self.side = side;
        self.revision = Some(rev);
        Ok(())
    }
    // A changed test can run during install. Defer possible shared keys to
    // the receipt: `changed` includes mode changes and edits reverted on disk.
    pub fn enqueue_changed(&mut self, call: &Call) -> io::Result<()> {
        use squeal_ci::endpoints::{here, object_format};
        let format = std::cell::LazyCell::new(|| object_format(&call.root).ok());
        self.submit(None, |f, side| {
            if !side.affected.contains(f)
                || side.states[f]["state"] != "no result"
                || !call.changed.contains(&f.path)
            {
                return false;
            }
            format.is_some_and(|fmt| {
                matches!(here(&call.root, &f.path, fmt), Ok((Some(blob), Some(_)))
                    if call.blobs.get(&f.path) != Some(&blob))
            })
        })
    }
    pub fn enqueue(&mut self, call: &Call, other: Option<&Queue>) -> io::Result<()> {
        let Some(live) = &self.live else {
            return Ok(());
        };
        if let Some(tree) = self.tree.as_deref() {
            self.facts = inputs::Facts::read(call, Path::new(tree), &mut self.side, live.end)
                .map_err(|e| io::Error::other(e.message()))?;
        }
        self.submit(other, |f, side| {
            call.args.all
                || side.affected.contains(f)
                || other.is_some_and(|q| q.asked.iter().any(|a| a.path == f.path))
                || !call.paths.is_empty()
        })?;
        match self.read(call, false) {
            Err(e) if e.kind() == io::ErrorKind::TimedOut => Ok(()),
            other => other,
        }
    }
    fn submit(
        &mut self,
        other: Option<&Queue>,
        select: impl Fn(&File, &Side) -> bool,
    ) -> io::Result<()> {
        let Some(live) = &self.live else {
            return Ok(());
        };
        let mut send = Vec::new();
        let mut force = Vec::new();
        for f in &self.side.selected {
            if select(f, &self.side) && self.asked.insert(f.clone()) {
                if self.facts.refused.contains_key(f) {
                    continue;
                }
                // A result at the identical key is shared. Do not race two
                // executions of the same missing check in this clone.
                let shared = other.is_some_and(|q| {
                    q.files.contains(f)
                        && q.side.states.get(f).is_some_and(|there| {
                            (known(there) || pending(there))
                                && there["key"] == self.side.states[f]["key"]
                        })
                });
                if self
                    .side
                    .states
                    .get(f)
                    .is_some_and(|s| s["state"] == "no result")
                {
                    // Report both admissions, but grant only one execution.
                    self.files.insert(f.clone());
                    if !shared && !pending(&self.side.states[f]) {
                        // A normal request joins the daemon's settled key,
                        // including bytes the producing lease never verified.
                        if self.side.unverified.contains(f) {
                            force.push(f.clone());
                        } else {
                            send.push(f.clone());
                        }
                    }
                }
            }
        }
        send.sort_by(|x, y| compare_utf16(&x.path, &y.path));
        live.queue(&send)?;
        for chunk in force.chunks(1024) {
            live.explicit(squeal_daemon::socket::Explicit::Force(chunk.to_vec()))?;
        }
        for f in &self.files {
            if let Some(state) = self.side.states.get_mut(f)
                && !pending(state)
            {
                set(state, "pending", "queued");
            }
        }
        Ok(())
    }
    pub fn receipt(&self, c: &Call) -> Value {
        let refs = |files: &HashSet<File>| files.iter().map(File::json).collect::<Vec<_>>();
        let pending: Vec<_> = self
            .side
            .states
            .iter()
            .filter_map(|(f, s)| {
                if s["state"] != "no result" {
                    return None;
                }
                Some(object! {"project"=>&f.project,"path"=>&f.path,"state"=>s.clone()})
            })
            .collect();
        object! {
            "phase"=>"queued","change"=>&c.changed,"named"=>&c.paths,"allMissing"=>c.args.all,
            "files"=>refs(&self.files),"asked"=>refs(&self.asked),"selects"=>self.side.affected.len() as i64,
            "revision"=>self.revision,"pending"=>pending,"facts"=>self.facts.json()
        }
    }
    pub fn admission(&mut self, c: &Call, v: &Value) {
        for row in list(&v["pending"]) {
            let f = file(row);
            self.side.pick(c, &f, &[]);
            if c.changed.contains(&f.path) {
                self.side.affected.insert(f.clone());
            }
            if self.side.selected.contains(&f) && pending(&row["state"]) {
                self.files.insert(f.clone());
            }
            self.side.states.insert(f, row["state"].clone());
        }
        if !self.files.is_empty() {
            self.revision = v["revision"].as_i64();
        }
    }
    pub fn join(&mut self, c: &Call, v: &Value) {
        self.scope.remember(c, v);
        self.facts.extend(&v["facts"]);
        self.asked.extend(list(&v["asked"]).iter().map(file));
        self.files.extend(
            list(&v["files"])
                .iter()
                .map(file)
                .filter(|f| self.side.selected.contains(f)),
        );
        for f in &self.side.selected {
            if self.side.states.get(f).is_some_and(pending) {
                self.files.insert(f.clone());
                self.began.insert(f.clone());
            }
        }
    }
    pub fn running(&self) -> bool {
        self.problem.is_none()
            && self
                .files
                .iter()
                .any(|f| self.side.states.get(f).is_some_and(pending))
    }
    pub fn resolved(&self) -> Vec<String> {
        sorted_unique(
            self.began
                .iter()
                .filter(|f| self.side.states.get(f).is_some_and(known))
                .map(|f| &f.path),
        )
    }
    pub fn summary(&self, at: bool) -> Value {
        let states = || self.files.iter().filter_map(|f| self.side.states.get(f));
        let running = states().filter(|s| pending(s)).count();
        let rest = self.side.states.values().filter(|s| pending(s)).count() - running;
        let mut value = object! {"files"=>self.files.len() as i64,"reached"=>if at{self.tree.is_some()}else{self.live.is_some() && !self.files.is_empty()},"known"=>states().filter(|s|known(s)).count() as i64,"running"=>running as i64,"queued"=>states().filter(|s|s["pending"]=="queued").count() as i64,"setupFailed"=>Vec::<Value>::new(),"problem"=>self.problem.clone(),"late"=>self.late,"rest"=>rest as i64};
        if at {
            set(&mut value, "tree", self.tree.clone());
            set(&mut value, "setup", self.setup.clone());
        } else {
            set(&mut value, "setup", false);
        }
        value
    }
}
