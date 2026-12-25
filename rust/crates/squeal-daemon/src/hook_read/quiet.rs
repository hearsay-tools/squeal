//! Most tool hooks have nothing to tell, and the store alone can say so: no
//! wait for the engine, no look at the disk, no count of every result
//! (032-577). It says so of what is recorded. An edit that the engine has not
//! read yet, and a result that lands later, are news for the next hook.
use super::*;
use crate::{context::Doubt, settlement::Bundle, surfaces};
use squeal_hooks::PiRegistration;

pub(crate) struct Quiet {
    /// Contact, what the side stores mark in silence, and first passes. Only
    /// these are compared again in the writer.
    pub bundle: Bundle,
    pub external: External,
    pub pi: Option<PiRegistration>,
    pub revision: i64,
    /// As `context::Quiet`. With it this is quiet only while no engine answers.
    pub commit: bool,
    /// Whether an edit of before `revision` can still be one that no test reads.
    pub unlisted: bool,
    /// The next Stop would have to decode every result.
    pub cold: bool,
}

/// What the store alone can say to a hook after a tool.
pub(crate) enum Asked {
    Quiet(Box<Quiet>),
    /// The only news are tests that pass now, as recorded at this revision.
    Fixes(i64),
    Doubt(Doubt),
}

impl Request<'_> {
    /// On any doubt the ordinary read decides. `busy` is whether the engine has
    /// work.
    pub(crate) fn quiet(
        &self,
        scratch: &Scratch,
        env: &WorktreeEnv,
        presence: Presence,
        (edited, busy): (bool, bool),
        handed: Option<&Generation>,
    ) -> io::Result<Asked> {
        self.check_time()?;
        let external = External::acquire(
            scratch,
            env,
            self.at,
            self.process,
            presence,
            VtPattern::Node24_21,
            self.end,
        )?;
        let sides =
            hook_registration::sides(external.policy()).map_err(|_| io::ErrorKind::InvalidData)?;
        let roots = Presentation::new(env)?.roots;
        let pin = self.pin;
        let mut fixes = None;
        let found = writer::snapshot(scratch, StoreKind::Main, |tx| {
            if delivery::debt(tx, pin, self.harness, handed)? != delivery::Debt::Clear {
                return Ok(Err("a registration that is owed"));
            }
            let first = match test_news::owed(tx, pin, self.at, &roots)? {
                test_news::Owed::Nothing => None,
                test_news::Owed::FirstPasses(first) => Some(first),
                test_news::Owed::Fixes => {
                    let wt = pin.key().identity().worktree_id.as_str();
                    let latest =
                        "SELECT coalesce(max(number),0) FROM revisions WHERE worktree_id=?";
                    fixes = Some(tx.query_row(latest, [wt], |r| r.get(0))?);
                    return Ok(Err("news of tests"));
                }
                test_news::Owed::Other(doubt) => return Ok(Err(doubt)),
            };
            let quiet = match external.quiet(tx, pin, edited, busy)? {
                Ok(quiet) => quiet,
                Err(doubt) => return Ok(Err(doubt)),
            };
            let mut bundle = Bundle::new(pin);
            let owed = pin.read(tx, crate::consumers::Slot::RegistrationOwed)?;
            bundle.patches.push(owed.guard());
            bundle.passes = first;
            let since = stop_facts::code_seen_up_to(tx, pin.key())?;
            let cold = test_news::cache::cold(tx, pin);
            Ok(Ok((quiet, bundle.heard(tx, false)?, since, cold)))
        })?;
        let (quiet, mut bundle, since, cold) = match found {
            Ok(found) => found,
            Err(doubt) => return Ok(fixes.map_or(Asked::Doubt(doubt), Asked::Fixes)),
        };
        if quiet.uncovered.iter().any(|p| env.root().join(p).exists()) {
            return Ok(Asked::Doubt("a changed file that no test reads"));
        }
        let target = surfaces::Target {
            consumer: pin.key().identity().clone(),
            generation: pin.generation().clone(),
        };
        let read = surfaces::Read {
            target: &target,
            at: self.at,
            since: since.as_ref(),
            boundary: surfaces::Boundary::Tool,
            command: self.command.as_str().ok_or(io::ErrorKind::InvalidInput)?,
            blocking: false,
        };
        let (code, lint, missing) = delivery::sides(scratch, read, &sides, false, None)?;
        if !code.lines.is_empty() || !lint.lines.is_empty() || !missing.is_empty() {
            return Ok(Asked::Doubt("news of code or lint"));
        }
        for patch in [code.patch, lint.patch].into_iter().flatten() {
            bundle = bundle.side(patch).map_err(|_| io::ErrorKind::InvalidData)?;
        }
        self.check_time()?;
        Ok(Asked::Quiet(Box::new(Quiet {
            bundle,
            external,
            pi: (self.harness == Harness::Pi).then_some(PiRegistration::Cleared),
            revision: quiet.revision,
            commit: quiet.commit,
            unlisted: quiet.refining,
            cold,
        })))
    }

    /// Before an edit only a regression is told, so the store alone can say
    /// that there is none (032-634). None on any doubt, as `quiet`. It claims
    /// nothing: the bundle has the contact, the turn it resumes and the end of
    /// a leaving child, and a failure that lands meanwhile is news for the next
    /// hook.
    pub(crate) fn no_regression(
        &self,
        scratch: &Scratch,
        env: &WorktreeEnv,
        handed: Option<&Generation>,
    ) -> io::Result<Option<Bundle>> {
        self.check_time()?;
        let roots = Presentation::new(env)?.roots;
        let pin = self.pin;
        let bundle = writer::snapshot(scratch, StoreKind::Main, |tx| {
            if delivery::debt(tx, pin, self.harness, handed)? != delivery::Debt::Clear
                || !test_news::no_regression(tx, pin, self.at, &roots)?
            {
                return Ok(None);
            }
            let mut bundle = Bundle::new(pin);
            let owed = pin.read(tx, crate::consumers::Slot::RegistrationOwed)?;
            bundle.patches.push(owed.guard());
            bundle.heard(tx, false).map(Some)
        })?;
        self.check_time()?;
        Ok(bundle)
    }
}

#[cfg(test)]
#[path = "../../tests/hook_read/quiet.rs"]
mod tests;
