//! A setup has a worktree state and a transition history, but no file key,
//! result, or reusable witness. Read the prior state inside the run transaction:
//! it survives a restart and an identical failure stays quiet after rollback.
use super::*;

impl Writer<'_> {
    pub(in crate::results) fn setups(
        &mut self,
        tx: &Transaction<'_>,
        b: &Captured,
        notes: &mut Vec<Notification>,
    ) -> Result<()> {
        let wt = &b.run.worktree;
        for (file, state) in &b.setups.failed {
            let id = self.ensure(file, &Check::Setup, b.at)?;
            self.setup(b, file, id, state, notes)?;
        }
        if b.setups.started.is_empty() {
            return Ok(());
        }
        // Use the partial known_states_non_pass index, not the full catalog
        // of a project on every green run. Collect before updating the index.
        let mut q = tx.prepare(
            "SELECT c.id,c.project,c.test_path FROM main.known_states s INDEXED BY known_states_non_pass CROSS JOIN checks c
             ON c.id=s.check_id WHERE s.worktree_id=? AND s.outcome!='pass'
             AND s.outcome='fail' AND c.kind='setup' ORDER BY c.project,c.test_path",
        )?;
        let mut rows = q.query([wt])?;
        let mut recovered = vec![];
        while let Some(row) = rows.next()? {
            let project = row.get_ref(1)?.as_str()?;
            if b.setups.started.contains(project) {
                recovered.push((
                    row.get(0)?,
                    TestFileRef::new(project, row.get_ref(2)?.as_str()?),
                ));
            }
        }
        for (id, file) in recovered {
            self.setup(b, &file, id, &setup_state(Outcome::Pass, None), notes)?;
        }
        Ok(())
    }

    fn setup(
        &mut self,
        b: &Captured,
        file: &TestFileRef,
        id: i64,
        state: &State,
        notes: &mut Vec<Notification>,
    ) -> Result<()> {
        let wt = &b.run.worktree;
        let before = self
            .stored
            .query_row(params![wt, id], |row| {
                Ok(setup_state(
                    history::outcome(row.get_ref(0)?.as_str()?)?,
                    row.get::<_, Option<String>>(1)?.map(Into::into),
                ))
            })
            .optional()?;
        let (path, line, column) = location(state.location.as_ref());
        self.state.execute(params![
            wt,
            id,
            outcome(state.outcome),
            "current",
            Option::<String>::None,
            b.revision,
            b.run.commit,
            state.duration_ms,
            path,
            line,
            column,
            text(&state.summary),
            text(&state.fingerprint)
        ])?;
        for step in transitions(
            before.as_slice(),
            std::slice::from_ref(state),
            &TempRoots::new(&["/tmp"]),
        ) {
            notes.push(self.append((wt, b.revision, b.at), file, id, &step)?);
        }
        Ok(())
    }
}

fn setup_state(outcome: Outcome, fingerprint: Option<JsString>) -> State {
    State {
        check: Check::Setup,
        outcome,
        duration_ms: None,
        location: None,
        summary: None,
        fingerprint,
    }
}
