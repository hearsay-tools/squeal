//! Most tool hooks have nothing to tell, and the store alone can say so: no
//! wait for the engine, no look at the disk, no count of every result
//! (032-577). It says so of what is recorded. An edit that the engine has not
//! read yet, and a result that lands later, are news for the next hook.
use super::*;
use crate::{context::Doubt, settlement::Bundle, surfaces};
use rusqlite::OptionalExtension;
use squeal_hooks::PiRegistration;

pub(crate) struct Quiet {
    /// Contact, and what the side stores and the tests mark in silence. Only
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
    /// A test became UNKNOWN, which needs the proof of the whole read. Nothing
    /// here says or marks it (032-625).
    pub unknown: bool,
}

/// What the store alone can say to a hook after a tool.
pub(crate) enum Asked {
    Quiet(Box<Quiet>),
    /// The only news are tests that pass now, as recorded at this revision. The
    /// agent has had a hook since.
    Fixes(i64),
    Doubt(Doubt),
}

/// Only a hook of an edit says it, so it stays owed to that edit (032-716).
pub(crate) const UNREAD: Doubt = "a changed file that no test reads";

/// The last revision, if it is older than the last hook of this agent. A newer
/// one can have this edit: then the engine answers at once and can confirm.
fn before_this_hook(tx: &rusqlite::Transaction<'_>, pin: &Pin) -> rusqlite::Result<Option<i64>> {
    let c = pin.key().identity();
    let older = "SELECT r.number FROM consumers c JOIN revisions r ON r.worktree_id=c.worktree_id
         AND r.number=(SELECT max(number) FROM revisions WHERE worktree_id=c.worktree_id)
         WHERE c.worktree_id=? AND c.session_id=? AND c.agent_id=?
             AND r.created_at<=max(c.last_seen_at,coalesce(c.last_delivered_at,0))";
    let agent = [&c.worktree_id, &c.session_id, &c.agent_id];
    tx.query_row(older, agent, |r| r.get(0)).optional()
}

impl Request<'_> {
    /// On any doubt the ordinary read decides. `busy` is whether the engine has
    /// work.
    pub(crate) fn quiet(
        &self,
        scratch: &Scratch,
        env: &WorktreeEnv,
        presence: Presence,
        (edited, busy, progress): (bool, bool, Option<(&str, i64)>),
        handed: Option<&Generation>,
    ) -> io::Result<Asked> {
        self.check_time()?;
        if self.writing.is_some_and(|(_, through)| through.is_none()) {
            return Ok(Asked::Doubt("a possible writer in this batch"));
        }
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
            if let Some((_, Some(through))) = self.writing {
                let edits = pin.read(tx, crate::consumers::Slot::Edits)?;
                if let Some(edits) = edits.stored()
                    && through > edits["since"].as_i64().unwrap_or_default()
                    && through > edits["write"][1].as_i64().unwrap_or_default()
                {
                    return Ok(Err("a witnessed writer in an earlier batch"));
                }
            }
            let mut unknown = false;
            let marks = match test_news::owed(tx, pin, self.at, &roots)? {
                test_news::Owed::Nothing => None,
                test_news::Owed::Marks(marks) => Some(marks),
                test_news::Owed::Unknown => {
                    unknown = true;
                    None
                }
                test_news::Owed::Fixes => {
                    fixes = before_this_hook(tx, pin)?;
                    return Ok(Err("news of tests"));
                }
                test_news::Owed::Other(doubt) => return Ok(Err(doubt)),
            };
            let mut quiet = match external.quiet(tx, pin, edited, busy, progress)? {
                Ok(quiet) => quiet,
                Err(doubt) => return Ok(Err(doubt)),
            };
            let mut bundle = Bundle::new(pin);
            bundle.patches.extend(quiet.progress.take());
            let owed = pin.read(tx, crate::consumers::Slot::RegistrationOwed)?;
            bundle.patches.push(owed.guard());
            bundle.marks = marks;
            let since = stop_facts::code_seen_up_to(tx, pin.key())?;
            let cold = test_news::cache::cold(tx, pin);
            let heard = bundle.heard(tx, false)?;
            Ok(Ok((quiet, heard, since, cold, unknown)))
        })?;
        let (quiet, mut bundle, since, cold, unknown) = match found {
            Ok(found) => found,
            Err(doubt) => return Ok(fixes.map_or(Asked::Doubt(doubt), Asked::Fixes)),
        };
        if quiet.uncovered.iter().any(|p| env.root().join(p).exists()) {
            return Ok(Asked::Doubt(UNREAD));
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
            unknown,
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
