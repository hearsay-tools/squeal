//! Judge off-line refs only when both the publisher's and the remote's
//! current first-parent histories are known in full. A late publisher
//! cannot delete the result of a newer main commit.
use super::{NETWORK, Refs, bytes, dates, held, local, sha};
use std::{
    collections::{HashMap, HashSet},
    path::Path,
};

const LIMIT: usize = 100_000;
const DAY: i64 = 86_400_000;

struct Line {
    shas: Vec<String>,
    incomplete: Option<String>,
}
fn first_parents(root: &Path, from: &str) -> Line {
    match local(
        root,
        &[
            "rev-list",
            "--first-parent",
            &format!("--max-count={LIMIT}"),
            from,
        ],
    ) {
        Err(e) => Line {
            shas: Vec::new(),
            incomplete: Some(format!("walking {from}'s history failed: {e}")),
        },
        Ok(s) => {
            let shas = s
                .lines()
                .filter(|s| !s.is_empty())
                .map(String::from)
                .collect::<Vec<_>>();
            let incomplete = (shas.len() >= LIMIT)
                .then(|| format!("walking {from}'s history stopped at {LIMIT} commits"));
            Line { shas, incomplete }
        }
    }
}
fn remote_main(root: &Path) -> Result<HashSet<String>, String> {
    let answer = bytes(
        root,
        &["ls-remote", "--symref", "origin", "HEAD"],
        NETWORK,
        true,
    )
    .map_err(|e| format!("origin's default branch cannot be read: {e}"))?;
    let text = String::from_utf8_lossy(&answer);
    let tip = text
        .lines()
        .filter_map(|s| s.strip_suffix("\tHEAD"))
        .find(|s| sha(s))
        .ok_or("origin names no default branch")?;
    if !held(root, tip) {
        return Err(format!(
            "this checkout does not hold {tip}, the tip of origin's default branch, so it cannot tell newer main commits from orphans"
        ));
    }
    let line = first_parents(root, tip);
    match line.incomplete {
        Some(why) => Err(why),
        None => Ok(line.shas.into_iter().collect()),
    }
}

#[derive(Default)]
pub(super) struct Plan {
    pub old: Vec<String>,
    pub orphans: Vec<String>,
    unplaced: usize,
    unjudged: Option<String>,
    shallow: bool,
}

pub(super) fn place(
    root: &Path,
    prefix: &str,
    commit: &str,
    existing: &Refs,
    keep: usize,
    now: i64,
) -> Plan {
    let line = first_parents(root, commit);
    let positions: HashMap<_, _> = line
        .shas
        .iter()
        .enumerate()
        .map(|(i, id)| (id, i))
        .collect();
    let mut off = Refs::new();
    let mut plan = Plan::default();
    for (id, oid) in existing {
        match positions.get(id) {
            None => {
                off.insert(id.clone(), oid.clone());
            }
            Some(i) if *i >= keep => plan.old.push(id.clone()),
            _ => (),
        }
    }
    plan.old.sort_by_key(|s| positions[s]);
    plan.shallow = local(root, &["rev-parse", "--is-shallow-repository"]).as_deref() != Ok("false");
    plan.unplaced = off.len();
    if off.is_empty() || plan.shallow {
        return plan;
    }
    let main = match line.incomplete.map_or_else(|| remote_main(root), Err) {
        Ok(main) => main,
        Err(why) => {
            plan.unjudged = Some(why);
            return plan;
        }
    };
    off.retain(|id, _| !main.contains(id));
    plan.unplaced = off.len();
    if off.is_empty() {
        return plan;
    }
    match dates::read(root, prefix, &off) {
        Err(e) => plan.unjudged = Some(format!("their age cannot be read: {e}")),
        Ok(dates) => {
            for id in off.keys() {
                if dates
                    .get(id)
                    .is_some_and(|date| now.saturating_sub(*date) > DAY)
                {
                    plan.orphans.push(id.clone());
                }
            }
            plan.unplaced -= plan.orphans.len();
        }
    }
    plan
}

impl Plan {
    pub fn report(&self, name: &str, keep: usize, pushed: &HashSet<String>) -> String {
        let refs = |n: usize| {
            if n == 1 {
                "1 ref".into()
            } else {
                format!("{n} refs")
            }
        };
        let took = |ids: &[String]| ids.iter().filter(|s| pushed.contains(*s)).count();
        let deleted = took(&self.old);
        let orphans = took(&self.orphans);
        let failed = self.old.len() + self.orphans.len() - deleted - orphans;
        let mut text = format!(
            "Published {name}; deleted {} beyond the newest {keep} main commits.\n",
            refs(deleted)
        );
        if orphans > 0 {
            let noun = if orphans == 1 { "ref" } else { "refs" };
            text.push_str(&format!("Deleted {orphans} orphan {noun}: off this commit's first-parent line and older than 24 hours.\n"));
        }
        if failed > 0 {
            text.push_str(&format!(
                "origin refused to delete {failed}; the next publish tries again.\n"
            ));
        }
        if self.unplaced > 0 {
            let why = if self.shallow {
                "this checkout is shallow; check out with fetch-depth: 0 to prune them".into()
            } else {
                format!(
                    "their commits are not on this commit's first-parent line, and {}",
                    self.unjudged
                        .as_deref()
                        .unwrap_or("they are 24 hours old or younger, or undated")
                )
            };
            text.push_str(&format!(
                "Kept {} it cannot place: {why}.\n",
                refs(self.unplaced)
            ));
        }
        text
    }
}
