//! Feed 106 the same pinned owner as 102 and 105. Matching never runs inside SQL.
use super::{Cut, Guard, Pin, Process, context};
use crate::commands;
use squeal_hooks::{Event, Harness};
use squeal_text::views::TestFileRef;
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
        let Some(selection) = source.select(&listing, e.omitted, &e.filters_from, self.end) else {
            return Ok(None);
        };
        // A fresh inventory can already have withdrawn a selected result.
        // Do not race dispatch to re-confirm a denial we cannot issue.
        if selection.indices().iter().any(|&i| !e.files[i].current) {
            return Ok(None);
        }
        let (candidate, guard) = self.project(pin, at, process, live, |tx, input| {
            if selection
                .indices()
                .iter()
                .any(|&i| input.closures[i].is_none())
            {
                return Ok(None);
            }
            selection.prepare(tx, pin, e, &input.status.header)
        })?;
        // project has rechecked the live evidence and SQL marks. Recheck
        // external recognition facts after releasing the snapshot.
        Ok(candidate.and_then(|p| p.confirm(e)).map(|d| (d, guard)))
    }
}
