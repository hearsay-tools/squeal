//! 026 D21.4: a run that was asked for while no pool was free starts once one
//! is. The latest of each kind is kept, in memory.
use super::*;
use crate::socket::Kept;
use squeal_remote::pool_router::WalkCut;
use squeal_store::repos::TestFileRef;

/// More kinds than a repository has groups that somebody asks for in a minute.
const KINDS: usize = 64;
/// As for a request whose client waits.
const PROMOTE_MS: u64 = 60_000;

#[derive(Default)]
pub(super) struct Requests(Vec<Kept>);

fn same_kind(a: &Kept, b: &Kept) -> bool {
    match (a, b) {
        (Kept::All { fast: a, .. }, Kept::All { fast: b, .. }) => a == b,
        (Kept::Group(a), Kept::Group(b)) => a == b,
        _ => false,
    }
}
/// A walk of a stack that does not wait is not dormant either.
fn bound(e: &WorktreeEngine) -> bool {
    e.remote().is_some_and(|r| match r.cut() {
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
        self.0.retain(|r| !same_kind(r, request));
        let kept = may_bind(e) && self.0.len() < KINDS;
        if kept {
            self.0.push(request.clone());
        }
        Ok(squeal_json::object! {"kept"=>kept, "bound"=>bound(e)})
    }
    /// One waits for the listing only, so the worktree is in use.
    pub fn due(&self, e: &WorktreeEngine) -> bool {
        !self.0.is_empty() && bound(e)
    }
}

impl Driver {
    pub(super) fn take_kept(&mut self, owner: &Owner, e: &mut WorktreeEngine) {
        if self.kept.0.is_empty() {
            return;
        }
        if !bound(e) {
            if !may_bind(e) {
                self.kept.0.clear();
            }
            return;
        }
        let c = e.control();
        if c.quiet {
            self.active(e);
            e.reconcile();
            return;
        }
        if !c.ready || c.conflict || e.tentative_inventory() {
            return;
        }
        let taken = match &self.kept.0[0] {
            &Kept::All { fast, force } => self.checkpoint.start_kept(owner, e, fast, force),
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
        self.kept.0.remove(0);
        self.active(e);
    }
}
