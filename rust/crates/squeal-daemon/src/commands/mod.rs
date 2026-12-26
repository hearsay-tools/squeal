//! Command recognition and proof of current answers (032-106). See NOTES.md for the two fences.
mod evidence;
mod store;
pub use evidence::{Denial, Proposal};
pub use store::Guard;
mod matcher;
mod source;
use matcher::MatchingFacts;
use source::Facts;
use squeal_hooks::{
    Event, Harness,
    before::{self, Listing, Plan},
};
use squeal_json::Value;
use squeal_text::views::TestFileRef;
use squeal_worktree::WorktreeEnv;
use std::{path::Path, time::Instant};

/// The session and event stay pinned across recognition, selection and the final policy check.
pub struct Source<'a> {
    env: &'a WorktreeEnv,
    session: &'a Path,
    event: &'a Event,
    harness: Harness,
    facts: Facts,
}

/// H's ordered indices into exactly these files. No database or engine lock while selecting.
pub struct Selection<'a> {
    source: &'a Source<'a>,
    files: &'a [TestFileRef],
    omitted: Option<usize>,
    filters_from: &'a [(String, String)],
    matching: MatchingFacts,
    selected: Vec<usize>,
    end: Instant,
}

impl<'a> Source<'a> {
    /// Call after normal adapter guards. Unavailable inputs cannot authorize a denial.
    pub fn read(
        env: &'a WorktreeEnv,
        session: &'a Path,
        harness: Harness,
        event: &'a Event,
    ) -> Option<Self> {
        let facts = Facts::read(env, session, event)?;
        Some(Self {
            env,
            session,
            event,
            harness,
            facts,
        })
    }

    /// Includes Skip, Resume and PeekPassToFail for the pre-tool dispatcher.
    pub fn plan<T>(&self, f: impl FnOnce(Plan<'_>) -> Option<T>) -> Option<T> {
        self.facts.plan(self.harness, self.event, |p, _| f(p))
    }

    fn configured(&self) -> Vec<&str> {
        self.facts.configured.iter().map(String::as_str).collect()
    }

    /// Include all configured projects and listing entries, not just apparent matches.
    pub fn select(
        &'a self,
        files: &'a [TestFileRef],
        omitted: Option<usize>,
        filters_from: &'a [(String, String)],
        end: Instant,
    ) -> Option<Selection<'a>> {
        if Instant::now() >= end || files.len() > crate::test_news::FILES {
            return None;
        }
        let mut budget: usize = 1024 * 1024;
        let mut names = std::collections::HashSet::new();
        for f in files {
            let (p, s) = (f.project.as_str()?, f.path.as_str()?);
            budget = budget.checked_sub(p.len() + s.len())?;
            if s.split('/').any(|part| matches!(part, "" | "." | ".."))
                || s.contains('\0')
                || p.contains('\0')
                || !names.insert((p, s))
            {
                return None;
            }
        }
        self.plan(|plan| {
            let Plan::Test { request, .. } = plan else {
                return None;
            };
            let command = request.command();
            let count = match command {
                before::Command::Vitest(v) => v.len(),
                before::Command::Jest { paths, .. } => paths.len(),
                _ => 0,
            };
            if count.checked_mul(files.len())? > 65536 {
                return None;
            }
            let listing = Listing {
                files,
                configured: &self.configured(),
                omitted,
                vitest_excludes: !self.facts.policy["vitest"]["exclude"]
                    .as_array()?
                    .is_empty(),
                filters_from,
                matching: &MatchingFacts::default(),
            };
            let matching = matcher::gather(self.env, command, &listing, end)?;
            let selected = before::resolve(
                command,
                &self.facts.root,
                &Listing {
                    matching: &matching,
                    ..listing
                },
            )?;
            (Instant::now() < end).then_some(Selection {
                source: self,
                files,
                omitted,
                filters_from,
                matching,
                selected,
                end,
            })
        })
    }
}

impl Selection<'_> {
    pub fn indices(&self) -> &[usize] {
        &self.selected
    }
}
