//! Feed 106 the same pinned owner as 102 and 105. Matching never runs inside SQL.
use super::{Cut, Guard, Pin, Process, context, proofs};
use crate::{commands, registration::evidence::File};
use squeal_engine::outcomes::{Check, Outcome};
use squeal_hooks::{Event, Harness, before};
use squeal_text::{check::CheckId, views::TestFileRef};
use std::{io, path::Path};

pub struct Command<'a> {
    pub session: &'a Path,
    pub event: &'a Event,
    pub harness: Harness,
}

impl Cut<'_> {
    /// A candidate only. Require both the returned guard and the denial's own
    /// guard in the immediate transaction. Neither None nor an error can spend.
    pub fn command(
        &self,
        pin: &Pin,
        at: i64,
        process: Option<&Process>,
        live: context::Presence,
        request: Command<'_>,
    ) -> io::Result<Option<(commands::Denial, Guard)>> {
        let env = self.owner.environment();
        let Some(source) =
            commands::Source::read(env, request.session, request.harness, request.event)
        else {
            return Ok(None);
        };
        let e = self.evidence();
        let listing: Vec<_> = e
            .files
            .iter()
            .map(|f| TestFileRef {
                project: f.project.as_str().into(),
                path: f.path.as_str().into(),
            })
            .collect();
        let Some(selection) = source.select(&listing, e.omitted, self.end) else {
            return Ok(None);
        };
        let mut checks = vec![vec![]; listing.len()];
        let mut left = 1024 * 1024;
        for &i in selection.indices() {
            checks[i] = observed(&e.files[i], &listing[i], &mut left)?;
        }
        let rows: Vec<_> = e
            .files
            .iter()
            .enumerate()
            .map(|(i, f)| commands::Row {
                file: &listing[i],
                key: proofs::key(f),
                current: f.current,
                phase: f.phase,
                run_id: f.known.as_ref().map(|k| k.run.run_id.as_str()),
                checks: &checks[i],
            })
            .collect();
        let (candidate, guard) = self.project(pin, at, process, live, |tx, input| {
            let header = &input.status.header;
            let view = commands::View {
                root: env.root(),
                registration: &e.registration,
                revision: e.revision,
                policy: e.policy(),
                growth: e.growth,
                fresh: e.fresh,
                listed: header.listed,
                complete: e.omitted == Some(0),
                refined: !e.refining && !header.pending,
                installed: !header.awaiting,
                omitted: e.omitted,
                rows: &rows,
            };
            if selection
                .indices()
                .iter()
                .any(|&i| input.fresh.files[i].closure.is_none())
            {
                return Ok(None);
            }
            Ok(selection.prepare(tx, pin, &view)?.map(|p| (p, view)))
        })?;
        // project has compared the complete live evidence and SQL marks, not
        // just the fields in View. Now confirm the external recognition facts.
        Ok(candidate
            .and_then(|(p, view)| p.confirm(&view))
            .map(|d| (d, guard)))
    }
}

fn observed(
    f: &File,
    file: &TestFileRef,
    left: &mut usize,
) -> io::Result<Vec<(CheckId, before::Outcome)>> {
    let mut checks = Vec::new();
    if let Some(run) = &f.known {
        for row in &run.checks {
            *left = left
                .checked_sub(f.project.len() + f.path.len())
                .ok_or(io::ErrorKind::FileTooLarge)?;
            let project = file.project.clone();
            let test_path = file.path.clone();
            let check = match &row.check {
                Check::File => CheckId::File { project, test_path },
                Check::Test(n) => CheckId::Test {
                    project,
                    test_path,
                    full_name: n.clone(),
                },
            };
            let outcome = match row.outcome {
                Outcome::Pass => before::Outcome::Pass,
                Outcome::Fail => before::Outcome::Fail,
                Outcome::Skip => before::Outcome::Skip,
                Outcome::Unknown => before::Outcome::Unknown,
            };
            checks.push((check, outcome));
        }
    }
    Ok(checks)
}
