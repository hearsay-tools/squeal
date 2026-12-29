//! 026 D21.4: a run that was asked for while no pool was free starts once one
//! is. The latest of each kind is kept, in memory. A client that waits for the
//! same lane at that moment makes the run of both.
use super::*;
use crate::socket::Kept;
mod narrow;
use squeal_remote::pool_router::WalkCut;
use squeal_store::repos::TestFileRef;

/// More kinds than a repository has groups that somebody asks for in a minute.
const KINDS: usize = 64;
/// As for a request whose client waits.
const PROMOTE_MS: u64 = 60_000;

/// For a waiting client to ask, once the files are listed. One that was killed
/// never does.
const LEAD_MS: u64 = 15_000;

#[derive(Default)]
pub(super) struct Requests {
    kept: Vec<Kept>,
    tickets: bool,
    reading: Option<narrow::Reading>,
    /// The lane (`fast`) of each client that will ask for a full run, and when
    /// it is no longer waited for.
    coming: Vec<(bool, Option<u64>)>,
}

fn same_kind(a: &Kept, b: &Kept) -> bool {
    match (a, b) {
        (Kept::All { fast: a, .. }, Kept::All { fast: b, .. }) => a == b,
        (Kept::Group(a), Kept::Group(b)) => a == b,
        _ => a == b,
    }
}
/// A walk of a stack that does not wait is not dormant either.
fn bound(e: &WorktreeEngine) -> bool {
    e.remote().is_none_or(|r| match r.cut() {
        Some(cut) => matches!(cut, WalkCut::Bound),
        None => !r.dormant(),
    })
}
/// Whether a pool can still come without another request: a stack that waits
/// for one looks again itself, any other only ends the walk that it began.
fn may_bind(e: &WorktreeEngine) -> bool {
    bound(e)
        || e.remote()
            .is_some_and(|r| r.waits_for_lease() || matches!(r.cut(), Some(WalkCut::Walking(_))))
}

impl Requests {
    /// Whether it is kept, and whether a pool is bound by now.
    pub fn keep(&mut self, e: &WorktreeEngine, request: &Kept) -> io::Result<squeal_json::Value> {
        // Remote paths have no local closure to select from (026 D21.4).
        let kept = may_bind(e) && !(e.remote().is_some() && matches!(request, Kept::Paths { .. }));
        let id = crate::primitives::random_hex()?;
        Ok(squeal_json::object! {"kept"=>kept && self.add(request), "bound"=>bound(e), "id"=>id})
    }
    /// Its client has left. A `--force` asked for before still counts.
    fn add(&mut self, request: &Kept) -> bool {
        let mut request = request.clone();
        if let Kept::All { fast, force } = &mut request {
            *force |= self.forced(*fast);
            self.came(*fast);
        }
        self.kept.retain(|r| !same_kind(r, &request));
        let room = self.kept.len() < KINDS;
        if room {
            self.kept.push(request);
        }
        room
    }
    fn forced(&self, fast: bool) -> bool {
        self.kept.contains(&Kept::All { fast, force: true })
    }
    /// A client asks for this lane as soon as the files are listed.
    pub fn comes(&mut self, fast: bool) {
        if self.coming.len() < KINDS {
            self.coming.push((fast, None));
        }
    }
    fn came(&mut self, fast: bool) {
        if let Some(at) = self.coming.iter().position(|c| c.0 == fast) {
            self.coming.remove(at);
        }
    }
    /// The first that no client is about to ask for itself, with the files
    /// listed.
    fn next(&mut self, now: u64) -> Option<usize> {
        self.coming
            .retain_mut(|c| *c.1.get_or_insert(now.saturating_add(LEAD_MS)) > now);
        self.kept.iter().position(|r| match r {
            Kept::All { fast, .. } => self.coming.iter().all(|c| c.0 != *fast),
            Kept::Group(_) | Kept::Paths { .. } => true,
        })
    }
    /// When a client is no longer waited for.
    pub fn look_at(&self) -> u64 {
        let waits = self.coming.iter().filter(|_| !self.kept.is_empty());
        waits.filter_map(|c| c.1).min().unwrap_or(u64::MAX)
    }
    /// One waits for the listing only, so the worktree is in use.
    pub fn due(&self, e: &WorktreeEngine) -> bool {
        (!self.kept.is_empty() || self.tickets) && bound(e)
    }
}

impl Driver {
    /// A client's own full run. It is also the kept one of its lane.
    pub(super) fn start_full(&mut self, owner: &Owner, e: &WorktreeEngine, mut call: Call) {
        let Command::Explicit(Explicit::Checkpoint { fast, force, .. }) = &mut call.command else {
            unreachable!()
        };
        let fast = *fast;
        *force |= self.kept.forced(fast);
        // A refused one asks again.
        for c in self.kept.coming.iter_mut().filter(|c| c.0 == fast) {
            c.1 = None;
        }
        if self.checkpoint.start(owner, e, call) {
            self.kept.came(fast);
            self.kept
                .kept
                .retain(|r| !matches!(r, Kept::All { fast: f, .. } if *f == fast));
        }
    }
    pub(super) fn take_kept(
        &mut self,
        owner: &Owner,
        e: &mut WorktreeEngine,
        analysis: &analysis::Analysis,
    ) {
        let c = e.control();
        let listed = bound(e) && !c.quiet && c.ready && !c.conflict && !e.tentative_inventory();
        let (waiting, ready) = owner.mail.release(listed, KINDS - self.kept.kept.len());
        self.kept.tickets = waiting;
        for request in ready {
            self.kept.add(&request);
        }
        if self.kept.kept.is_empty() && self.kept.coming.is_empty() && !(waiting && c.quiet) {
            return;
        }
        let next = if listed {
            self.kept.next(owner.pool.now())
        } else {
            self.kept.coming.iter_mut().for_each(|c| c.1 = None);
            None
        };
        if self.kept.kept.is_empty() && !waiting {
            return;
        }
        if !bound(e) {
            if !may_bind(e) {
                self.kept.kept.clear();
            }
            return;
        }
        if c.quiet {
            self.active(e);
            e.reconcile();
            return;
        }
        let Some(next) = next else { return };
        let taken = match &self.kept.kept[next] {
            &Kept::All { fast, force } => self.checkpoint.start_kept(owner, e, fast, force),
            run @ Kept::Paths { .. } => {
                narrow::request(owner, e, analysis, run, &mut self.kept.reading)
            }
            Kept::Group(name) => {
                let view = e.status_view();
                let files: Vec<_> = view
                    .file_details()
                    .filter(|row| row.owner.is_some_and(|g| g.name == name.as_str()))
                    .filter(|row| !row.file.current)
                    .map(|row| TestFileRef::new(row.file.project, row.file.path))
                    .collect();
                let until = owner.pool.now().saturating_add(PROMOTE_MS);
                if files.is_empty() {
                    Ok(true)
                } else {
                    e.request(&files, until).map(|()| true)
                }
            }
        };
        match taken {
            Ok(false) => return,
            Ok(true) => (),
            Err(why) => eprintln!("a kept request did not start: {why}"),
        }
        self.kept.kept.remove(next);
        self.active(e);
    }
}
