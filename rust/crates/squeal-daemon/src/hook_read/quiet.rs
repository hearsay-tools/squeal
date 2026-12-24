//! Most tool hooks have nothing to tell, and the store alone can say so: no
//! wait for the engine, no look at the disk, no count of every result
//! (032-577). It says so of what is recorded. An edit that the engine has not
//! read yet, and a result that lands later, are news for the next hook.
use super::*;
use crate::{settlement::Bundle, surfaces};
use squeal_hooks::PiRegistration;

pub(crate) struct Quiet {
    /// Contact, what the side stores mark in silence, and first passes. Only
    /// these are compared again in the writer.
    pub bundle: Bundle,
    pub external: External,
    pub pi: Option<PiRegistration>,
    pub revision: i64,
    /// Whether an edit of before `revision` can still be one that no test reads.
    pub unlisted: bool,
    /// The next Stop would have to decode every result.
    pub cold: bool,
}

impl Request<'_> {
    /// None on any doubt: then the ordinary read decides. `busy` is whether the
    /// engine has work.
    pub(crate) fn quiet(
        &self,
        scratch: &Scratch,
        env: &WorktreeEnv,
        presence: Presence,
        (edited, busy): (bool, bool),
        handed: Option<&Generation>,
    ) -> io::Result<Option<Quiet>> {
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
        let found = writer::snapshot(scratch, StoreKind::Main, |tx| {
            if delivery::debt(tx, pin, self.harness, handed)? != delivery::Debt::Clear {
                return Ok(None);
            }
            let Some(tests) = test_news::silence(tx, pin, self.at, &roots)? else {
                return Ok(None);
            };
            let Some(quiet) = external.quiet(tx, pin, edited, busy)? else {
                return Ok(None);
            };
            let mut bundle = Bundle::new(pin);
            let owed = pin.read(tx, crate::consumers::Slot::RegistrationOwed)?;
            bundle.patches.push(owed.guard());
            if let test_news::Silence::Passes(passes) = tests {
                bundle.passes = Some(passes);
            }
            let since = stop_facts::code_seen_up_to(tx, pin.key())?;
            let cold = test_news::cache::cold(tx, pin);
            Ok(Some((quiet, bundle.heard(tx, false)?, since, cold)))
        })?;
        let Some((quiet, mut bundle, since, cold)) = found else {
            return Ok(None);
        };
        if quiet.uncovered.iter().any(|p| env.root().join(p).exists()) {
            return Ok(None);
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
            return Ok(None);
        }
        for patch in [code.patch, lint.patch].into_iter().flatten() {
            bundle = bundle.side(patch).map_err(|_| io::ErrorKind::InvalidData)?;
        }
        self.check_time()?;
        Ok(Some(Quiet {
            bundle,
            external,
            pi: (self.harness == Harness::Pi).then_some(PiRegistration::Cleared),
            revision: quiet.revision,
            unlisted: quiet.refining,
            cold,
        }))
    }
}

#[cfg(test)]
#[path = "../../tests/hook_read/quiet.rs"]
mod tests;
