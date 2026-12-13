//! Adapt the same live rows to both readers. Never manufacture current checks from SQL.
use super::{Evidence, context, test_news};
use crate::registration::evidence::File;
use rusqlite::Result;
use squeal_engine::outcomes::{Check, Outcome};
use squeal_json::JsString;
use squeal_scheduler::Phase;
use squeal_states::model;
use std::io::{
    self,
    ErrorKind::{FileTooLarge, InvalidData},
};

pub(super) fn key(f: &File) -> Option<&str> {
    f.keyed.then_some(f.key.as_str())
}

struct Checks {
    file: model::TestFileRef,
    ids: Vec<model::CheckId>,
}

impl Checks {
    fn new(f: &File, left: &mut usize) -> io::Result<Self> {
        let file = model::TestFileRef::new(&f.project, &f.path);
        let mut ids = Vec::new();
        if let Some(run) = &f.known {
            for row in &run.checks {
                if f.current {
                    // The status reader uses one owned TEXT identity per check. Bound
                    // repetition of project and path, not just distinct engine names.
                    *left = left
                        .checked_sub(f.project.len() + f.path.len())
                        .ok_or(FileTooLarge)?;
                    let (kind, full_name) = match &row.check {
                        Check::File => (model::Kind::File, None),
                        Check::Test(n) => (
                            model::Kind::Test,
                            Some(n.as_str().ok_or(InvalidData)?.to_owned()),
                        ),
                    };
                    ids.push(model::CheckId {
                        kind,
                        project: f.project.clone(),
                        test_path: f.path.clone(),
                        full_name,
                    });
                }
            }
        }
        Ok(Self { file, ids })
    }
    fn tests<'a>(f: &'a File, checks: &'a [test_news::CheckProof<'a>]) -> test_news::FileProof<'a> {
        test_news::FileProof {
            project: &f.project,
            path: &f.path,
            key: key(f),
            current: f.current,
            phase: f.phase,
            known: f.known.as_ref().map(|k| test_news::RunProof {
                producer: &k.run.worktree,
                run: &k.run.run_id,
                revision: k.run.revision,
                key: k.key.as_deref(),
                checks,
            }),
        }
    }
    fn current<'a>(&'a self, f: &'a File) -> Result<Vec<context::CheckProof<'a>>> {
        if !f.current {
            return Ok(Vec::new());
        }
        let k = f.known.as_ref().ok_or(rusqlite::Error::InvalidQuery)?;
        let result_key = k.key.as_deref().ok_or(rusqlite::Error::InvalidQuery)?;
        self.ids
            .iter()
            .zip(&k.checks)
            .map(|(check, row)| {
                let outcome = match row.outcome {
                    Outcome::Pass => model::Outcome::Pass,
                    Outcome::Fail => model::Outcome::Fail,
                    Outcome::Skip => model::Outcome::Skip,
                    Outcome::Unknown => model::Outcome::Unknown,
                };
                let fingerprint = row
                    .fingerprint
                    .as_ref()
                    .map(|fp| fp.as_str().ok_or(rusqlite::Error::InvalidQuery))
                    .transpose()?;
                Ok(context::CheckProof {
                    check,
                    outcome,
                    fingerprint,
                    result_key,
                })
            })
            .collect()
    }
}

pub(super) struct Adapter {
    checks: Vec<Checks>,
}
impl Adapter {
    pub(super) fn new(e: &Evidence) -> io::Result<Self> {
        let mut left = 1024 * 1024;
        let checks = e
            .files
            .iter()
            .map(|f| Checks::new(f, &mut left))
            .collect::<io::Result<_>>()?;
        Ok(Self { checks })
    }
    pub(super) fn with<T>(
        &self,
        e: &Evidence,
        worktree: &str,
        closures: &[Option<Vec<JsString>>],
        project: impl FnOnce(test_news::Proof<'_>, &context::Fresh<'_>) -> Result<T>,
    ) -> Result<T> {
        let rows = self.checks.iter().zip(&e.files);
        let checks: Vec<Vec<_>> = e
            .files
            .iter()
            .map(|f| {
                f.known
                    .iter()
                    .flat_map(|run| &run.checks)
                    .map(|row| test_news::CheckProof {
                        check: &row.check,
                        outcome: row.outcome,
                    })
                    .collect()
            })
            .collect();
        let tests: Vec<_> = e
            .files
            .iter()
            .zip(&checks)
            .map(|(f, c)| Checks::tests(f, c))
            .collect();
        let current = rows
            .clone()
            .map(|(c, f)| c.current(f))
            .collect::<Result<Vec<_>>>()?;
        let files: Vec<_> = rows
            .enumerate()
            .map(|(i, (c, f))| context::FileProof {
                file: &c.file,
                key: key(f),
                pending: match f.phase {
                    Some(Phase::Queued) => Some(model::Phase::Queued),
                    Some(Phase::Running(_)) => Some(model::Phase::Running),
                    _ => None,
                },
                current: &current[i],
                closure: closures[i].as_deref(),
                // No overrun producer in the scratch engine. Never advertise one.
                overrunning: false,
            })
            .collect();
        project(
            test_news::Proof {
                worktree,
                revision: e.revision,
                growth: e.growth.ok_or(rusqlite::Error::InvalidQuery)?,
                files: &tests,
            },
            &context::Fresh {
                worktree,
                revision: e.revision,
                refined: !e.refining,
                files: &files,
            },
        )
    }
}
