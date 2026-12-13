//! Compare each selected file to an independent fresh observation, not just a revision or count.
use super::{Listing, Resolved, TestRequest, recognize, resolve};
use squeal_json::JsString;
use squeal_text::{
    check::CheckId, detail::checks::Validity, views::TestFileRef,
    work::focused_views::SourceLocation,
};
use std::collections::HashMap;

pub struct Live<'a> {
    pub revision: i64,
    pub alive: bool,
    /// A nonquiet refresh of this registration, still valid after projection and peer check.
    pub fresh: bool,
    pub listed: bool,
    /// Untruncated inventory joined to the current policy and matching engine listing.
    pub complete: bool,
    pub refined: bool,
    pub installed: bool,
    pub deny_when_current: bool,
    pub resolved: Resolved<'a>,
    pub listing: Listing<'a>,
    /// One proof per listing entry, in the same order. No matching by path alone.
    pub evidence: &'a [FileEvidence<'a>],
}

pub struct FileEvidence<'a> {
    pub key: Option<&'a str>,
    /// None if withdrawn, unknown, unverified, or the closure does not match the live inputs.
    pub engine_key: Option<&'a str>,
    pub pending: bool,
    pub engine: &'a [Observed<'a>],
    pub states: &'a [State<'a>],
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Pass,
    Fail,
    Skip,
    Unknown,
}

#[derive(Clone, Copy)]
pub struct Observed<'a> {
    pub check: &'a CheckId,
    pub outcome: Outcome,
}

pub struct Inherited<'a> {
    pub worktree_id: &'a JsString,
    pub root: Option<&'a JsString>,
    pub commit: Option<&'a JsString>,
}

pub struct State<'a> {
    pub result: Observed<'a>,
    pub validity: Validity,
    pub summary: Option<&'a JsString>,
    pub location: Option<&'a SourceLocation>,
    /// Only inherited (not own or imported) states contribute to the source count.
    pub inherited: Option<Inherited<'a>>,
}

impl Live<'_> {
    pub(super) fn answered(&self, request: &TestRequest<'_>) -> Option<Vec<usize>> {
        if !(self.alive
            && self.fresh
            && self.listed
            && self.complete
            && self.refined
            && self.installed
            && self.deny_when_current)
            || self.evidence.len() != self.listing.files.len()
        {
            return None;
        }
        let source = request.source;
        let ctx = self.resolved.context;
        if source.input != self.resolved.input
            || source.context.root != ctx.root
            || source.context.cwd != ctx.cwd
            || recognize(request.text, ctx)? != request.command
        {
            return None;
        }
        let selected = resolve(&request.command, ctx.root, &self.listing)?;
        for &i in &selected {
            self.evidence[i].verify(&self.listing.files[i])?;
        }
        Some(selected)
    }
}

#[derive(Hash, PartialEq, Eq)]
enum WithinFile<'a> {
    Test(&'a JsString),
    File,
    Setup,
}

fn identity<'a>(check: &'a CheckId, file: &TestFileRef) -> Option<WithinFile<'a>> {
    let (project, path, kind) = match check {
        CheckId::Test {
            project,
            test_path,
            full_name,
        } => (project, test_path, WithinFile::Test(full_name)),
        CheckId::File { project, test_path } => (project, test_path, WithinFile::File),
        CheckId::Setup { project, test_path } => (project, test_path, WithinFile::Setup),
    };
    (project == &file.project && path == &file.path).then_some(kind)
}

impl FileEvidence<'_> {
    fn verify(&self, file: &TestFileRef) -> Option<()> {
        if self.pending
            || self.key?.is_empty()
            || self.key != self.engine_key
            || self.engine.is_empty()
            || self.engine.len() != self.states.len()
        {
            return None;
        }
        let mut expected = HashMap::new();
        for observed in self.engine {
            if observed.outcome == Outcome::Unknown
                || expected
                    .insert(identity(observed.check, file)?, observed.outcome)
                    .is_some()
            {
                return None;
            }
        }
        for state in self.states {
            if state.validity != Validity::Current
                || expected.remove(&identity(state.result.check, file)?)? != state.result.outcome
            {
                return None;
            }
        }
        Some(())
    }
}
