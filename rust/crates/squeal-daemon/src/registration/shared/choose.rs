//! Nearest first-parent export of the merge base. A miss can borrow an older
//! export, but retries concern only the exact base and stop at the deadline.
use super::*;
use crate::primitives::lower_oid;
#[derive(Default)]
pub(super) struct Search {
    upstream: Option<(String, Option<(String, String)>)>,
    looks: HashMap<(String, String), Look>,
}
struct Look {
    next: Option<Instant>,
    until: Instant,
    // Kept on disk, but not yet in `imports` if a local run won admission.
    // It stays until a take of it completed, or nobody has it any more.
    pending: Option<(String, String)>,
}
impl Search {
    pub fn look(&mut self, work: &Work<'_>) -> Option<Instant> {
        let (remote, branch) = work.upstream(&mut self.upstream)?;
        let input = work.input;
        let base = work.text(&["merge-base", &input.head, &branch], 30)?;
        if !lower_oid(&base) {
            return None;
        }
        let key = (input.prefix.clone(), base.clone());
        let first = !self.looks.contains_key(&key);
        let look = self.looks.entry(key.clone()).or_insert(Look {
            next: None,
            until: Instant::now() + input.window,
            pending: None,
        });
        if look.pending.is_some() && look.next.is_some_and(|at| Instant::now() < at) {
            return look.next;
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
        let next = look.next;
        if input.stopped() {
            self.looks.remove(&key);
        }
        next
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
            return Ok(());
        }
        if !first && !lost && look.next.is_none_or(|at| Instant::now() < at) {
            return Ok(());
        }
        let retry = !first && !lost;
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
        let listed = listed.unwrap_or_default();
        if !listed.contains_key(base) && window > 0 {
            let now = Instant::now();
            if first {
                look.until = now + self.input.window;
            }
            if now >= look.until {
                expired();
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
            if walked.as_ref().and_then(|s| s.lines().last()) != Some(commit) {
                self.note(&format!(
                    "refused {reference}: its commit is not on {branch}'s first-parent line"
                ));
                if lost && walked.is_some() {
                    self.forget(look);
                }
                continue;
            }
            match self.fetch(remote, &reference, oid) {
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
                None => self.note(&format!(
                    "could not fetch {reference} on {remote}; tests run here as before"
                )),
            }
            break;
        }
        Ok(())
    }
    /// The lost export cannot be had again.
    fn forget(&self, look: &mut Look) {
        look.pending = None;
        self.settled();
    }
}
