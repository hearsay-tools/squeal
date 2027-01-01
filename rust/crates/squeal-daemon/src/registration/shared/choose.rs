//! Nearest first-parent export of the merge base. A miss can borrow an older
//! export, but retries concern only the exact base and stop at the deadline.
//! After a failure of Git the whole look is made again until it has an answer,
//! each time after twice the pause and at most ten minutes (032-1349).
use super::*;
use crate::primitives::lower_oid;
use reuse::Pause;
#[derive(Default)]
pub(super) struct Search {
    upstream: Option<(String, Option<(String, String)>)>,
    looks: HashMap<(String, String, String), Look>,
}
struct Look {
    next: Option<Instant>,
    until: Instant,
    // Kept on disk, but not yet in `imports` if a local run won admission.
    // It stays until a take of it completed, or nobody has it any more.
    pending: Option<(String, String)>,
    // Git failed: the walk, or the fetch of this object (032-1349).
    failed: Option<(String, Pause)>,
}
impl Look {
    fn fail(&mut self, what: &str, every: Duration) {
        let same = self.failed.take().filter(|(of, _)| of == what);
        self.failed = Some((what.into(), Pause::after(same.map(|(_, p)| p), every)));
    }
}
impl Search {
    pub fn look(&mut self, work: &Work<'_>) -> Option<Instant> {
        let input = work.input;
        let found = self.start(work);
        let (remote, branch, base) = {
            let mut last = input.last.lock().unwrap();
            // Without an answer from Git what is open stays open.
            last.start = found.or_else(|| last.start.take());
            last.start.clone()?
        };
        let key = (remote.clone(), input.prefix.clone(), base.clone());
        let first = !self.looks.contains_key(&key);
        let look = self.looks.entry(key.clone()).or_insert(Look {
            next: None,
            until: Instant::now() + input.window,
            pending: None,
            failed: None,
        });
        if look.pending.is_some() && look.next.is_some_and(|at| Instant::now() < at) {
            return look.next;
        }
        // A new worktree does not wait for the failures of the others.
        if let Some((_, pause)) = &mut look.failed
            && input.first.ended.get().is_none()
        {
            pause.until = work.began;
        }
        if let Err(e) = work.search(&remote, &branch, &base, first, look)
            && !input.stopped()
        {
            if e.kind() == io::ErrorKind::WouldBlock {
                look.next = Some(Instant::now() + input.every);
            } else {
                look.next = None;
            }
            work.note(&format!(
                "could not take results: {e}; tests run here as before"
            ));
        }
        // Nothing came of a try, whatever stopped it.
        if let Some((what, pause)) = &look.failed
            && pause.over(work.began)
        {
            look.fail(&what.clone(), input.every);
        }
        let failed = look.failed.as_ref().map(|(_, pause)| pause.until);
        if let Some(at) = failed {
            work.later(at);
        }
        let next = look.next.into_iter().chain(failed).min();
        if input.stopped() {
            self.looks.remove(&key);
        }
        next
    }
    fn start(&mut self, work: &Work<'_>) -> Option<(String, String, String)> {
        let (remote, branch) = work.upstream(&mut self.upstream)?;
        let base = work.text(&["merge-base", &work.input.head, &branch], 30)?;
        lower_oid(&base).then_some((remote, branch, base))
    }
}
impl Work<'_> {
    fn search(
        &self,
        remote: &str,
        branch: &str,
        base: &str,
        first: bool,
        look: &mut Look,
    ) -> io::Result<()> {
        let prefix = &self.input.prefix;
        let Some(line) = self.text(
            &["rev-list", "--first-parent", "--max-count=1000", base],
            30,
        ) else {
            if look.failed.is_none() {
                self.note("could not read the commits; tests run here as before");
            }
            // The next try that is due lists as well.
            look.next = None;
            if look.failed.as_ref().is_none_or(|(_, p)| p.over(self.began)) {
                look.fail("", self.input.every);
            }
            return Ok(());
        };
        let candidates: Vec<_> = line.lines().filter(|s| lower_oid(s)).collect();
        let mut held = self.held()?;
        let mut first_take = None;
        if let Some((commit, hash)) = &look.pending
            && !held.contains_key(commit)
        {
            held.insert(commit.clone(), hash.clone());
            first_take = Some(commit.clone());
        }
        let mut last = candidates
            .iter()
            .position(|&s| held.contains_key(s))
            .unwrap_or(candidates.len());
        self.clear(&candidates[..last])?;
        let mut lost = false;
        if let Some(&commit) = candidates.get(last)
            && !self.reuse(commit, &held[commit], first_take.as_deref() == Some(commit))?
        {
            last += 1;
            lost = true;
        }
        if !lost {
            look.pending = None;
        }
        if last == 0 {
            look.next = None;
            look.failed = None;
            return Ok(());
        }
        // A try that failed is made again as a whole, but not in its pause.
        let again = look.failed.as_ref().map(|(_, p)| p.over(self.began));
        let retry = !first && !lost && again != Some(true);
        if (retry && look.next.is_none_or(|at| Instant::now() < at))
            || (lost && again == Some(false))
        {
            return Ok(());
        }
        look.next = None;
        let window = self.input.window.as_secs();
        let expired = || {
            self.note(&format!(
                "{remote} had no {prefix}/{base} after {window} s; tests run here as before"
            ))
        };
        if retry && Instant::now() > look.until + Duration::from_secs(1) {
            expired();
            return Ok(());
        }
        let listed = self.list(remote);
        if listed.is_none() && !retry {
            self.note(&format!(
                "could not list {prefix} on {remote}; tests run here as before"
            ));
        }
        if lost
            && listed
                .as_ref()
                .is_some_and(|l| !l.contains_key(candidates[last - 1]))
        {
            self.forget(look);
        }
        let answered = listed.is_some();
        let listed = listed.unwrap_or_default();
        if !listed.contains_key(base) && window > 0 {
            let now = Instant::now();
            if first {
                look.until = now + self.input.window;
            }
            if now >= look.until {
                if again != Some(true) {
                    expired();
                }
            } else {
                look.next = Some(look.until.min(now + self.input.every));
            }
        }
        for &commit in &candidates[..if retry { 1 } else { last }] {
            let Some(oid) = listed.get(commit) else {
                continue;
            };
            let reference = format!("{prefix}/{commit}");
            let walked = self.text(
                &[
                    "rev-list",
                    "--first-parent",
                    branch,
                    "--not",
                    &format!("{commit}^@"),
                ],
                30,
            );
            if walked.is_none() {
                self.unfetched(look, &reference, remote, oid);
                break;
            }
            if walked.as_ref().and_then(|s| s.lines().last()) != Some(commit) {
                self.note(&format!(
                    "refused {reference}: its commit is not on {branch}'s first-parent line"
                ));
                if lost {
                    self.forget(look);
                }
                continue;
            }
            let fetched = self.fetch(remote, &reference, oid);
            if fetched.is_some() {
                look.failed = None;
            }
            match fetched {
                Some(bytes) => match self.take(commit, &bytes, true, None) {
                    Ok(()) => look.pending = None,
                    Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                        look.pending =
                            Some((commit.into(), squeal_keys::digest::sha256_hex(&[&bytes])));
                        self.failed();
                        return Err(e);
                    }
                    Err(e) => {
                        self.note(&format!("refused {reference}: {e}"));
                        if lost {
                            self.forget(look);
                        }
                    }
                },
                None => self.unfetched(look, &reference, remote, oid),
            }
            break;
        }
        // All that was listed had its answer.
        if answered
            && !retry
            && look
                .failed
                .as_ref()
                .is_some_and(|(_, p)| p.over(self.began))
        {
            look.failed = None;
        }
        Ok(())
    }
    fn unfetched(&self, look: &mut Look, reference: &str, remote: &str, oid: &str) {
        // One note, not one for each try.
        if look.failed.as_ref().is_none_or(|(of, _)| of != oid) {
            self.note(&format!(
                "could not fetch {reference} on {remote}; tests run here as before"
            ));
        }
        look.fail(oid, self.input.every);
    }
    /// The lost export cannot be had again.
    fn forget(&self, look: &mut Look) {
        look.pending = None;
        self.settled();
    }
}
