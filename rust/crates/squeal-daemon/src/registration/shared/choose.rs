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
        next.into_iter().chain(work.again.get()).min()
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
        if let Some((commit, hash)) = &look.pending {
            held.entry(commit.clone()).or_insert_with(|| hash.clone());
        }
        let mut last = candidates
            .iter()
            .position(|&s| held.contains_key(s))
            .unwrap_or(candidates.len());
        self.clear(&candidates[..last])?;
        let mut lost = false;
        if let Some(&commit) = candidates.get(last)
            && !self.reuse(commit, &held[commit])?
        {
            last += 1;
            lost = true;
        }
        look.pending = None;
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
                continue;
            }
            match self.fetch(remote, &reference, oid) {
                Some(bytes) => {
                    if let Err(e) = self.take(commit, &bytes, true, None) {
                        if e.kind() == io::ErrorKind::WouldBlock {
                            look.pending =
                                Some((commit.into(), squeal_keys::digest::sha256_hex(&[&bytes])));
                            return Err(e);
                        }
                        self.note(&format!("refused {reference}: {e}"));
                    }
                }
                None => self.note(&format!(
                    "could not fetch {reference} on {remote}; tests run here as before"
                )),
            }
            break;
        }
        Ok(())
    }
}
