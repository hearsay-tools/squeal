//! What is known of a runner and of a place before anything runs (032 D17).
//!
//! Two tables. A runner can run in more than one place, so neither table is a
//! product of both; [`At`] is one runner in one place, for the questions
//! that need both answers. A fact is named after the question, not after the
//! types that say yes today. No fact is stored, sent or part of a key.
//!
//! What the engine makes a host do is no fact: that is a method of the host.
//! A new runner or place does not compile until every fact is stated for it.
//!
//! `expect` marks an item that holds a fact no branch asks yet. The slice that
//! asks the last one in it removes the mark, S6 of the design at the latest.
//! Not that of [`RunnerFacts`]: no slice asks `closure_names_imports`, because
//! `walked` in `learn.rs` looks at the walk itself.
use super::{Host, HostRunner, Spec};
use squeal_policy::Kind;

mod place;
#[cfg_attr(not(test), expect(unused_imports))]
pub(in crate::assembly) use place::{Cancel, Evidence, LossOwner, Place, ProducerProof, Routable};

/// The runner that the wire names. Its id, configuration key and name are
/// those of [`Kind`].
pub(in crate::assembly) fn kind(runner: HostRunner) -> Kind {
    match runner {
        HostRunner::Vitest => Kind::Vitest,
        HostRunner::NodeTest => Kind::NodeTest,
        HostRunner::Pytest => Kind::Pytest,
        HostRunner::Jest => Kind::Jest,
    }
}

/// How many files one backlog slot takes. A runner without slots gives a
/// long run up instead, for a file that somebody waits for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::assembly) enum Slot {
    None,
    One,
    /// The project's `batchSize`.
    Batch,
}

/// Whether a run reports what it read before its first test file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::assembly) enum StartupReads {
    Never,
    /// If the policy has `observe.runtimeInputs`.
    Observed,
    Always,
}

#[cfg_attr(not(test), expect(dead_code))]
pub(in crate::assembly) struct RunnerFacts {
    /// Here it needs no Node host.
    pub native: bool,
    /// A project can name the Node that runs it.
    pub own_node: bool,
    pub slot: Slot,
    /// A second session may run beside the one that lists.
    pub separate_pass: bool,
    pub startup_reads: StartupReads,
    /// The `include` of its projects wakes a sleeping machine. The files of
    /// the others count by their extension alone.
    pub wake_globs: bool,
    /// Its files can be listed while the machine sleeps.
    pub dormant_listing: bool,
    /// A complete walk of a file says what each module imports. Only then can
    /// a run be compared with the walk, and need no new listing (032-602).
    pub closure_names_imports: bool,
    /// A file can start with a stored result: another worktree's, or its own of
    /// an earlier state. Yes for all four since pytest's key names the install
    /// that its listing read (032-736), so the place alone decides today.
    pub takes_stored_results: bool,
    /// But not if its walk names no imports: the walk is incomplete then, and
    /// the loads can differ at the same key. Never for pytest and Jest, whose
    /// walks name none.
    pub missing_imports_block_reuse: bool,
}

pub(in crate::assembly) fn runner(kind: Kind) -> RunnerFacts {
    match kind {
        Kind::Vitest => RunnerFacts {
            native: false,
            own_node: false,
            slot: Slot::None,
            separate_pass: true,
            startup_reads: StartupReads::Observed,
            wake_globs: false,
            dormant_listing: true,
            closure_names_imports: true,
            takes_stored_results: true,
            missing_imports_block_reuse: false,
        },
        Kind::NodeTest => RunnerFacts {
            native: false,
            own_node: true,
            slot: Slot::One,
            separate_pass: false,
            startup_reads: StartupReads::Never,
            wake_globs: true,
            dormant_listing: true,
            closure_names_imports: true,
            takes_stored_results: true,
            missing_imports_block_reuse: true,
        },
        Kind::Pytest => RunnerFacts {
            native: true,
            own_node: false,
            slot: Slot::Batch,
            separate_pass: false,
            startup_reads: StartupReads::Always,
            wake_globs: true,
            dormant_listing: false,
            closure_names_imports: false,
            takes_stored_results: true,
            missing_imports_block_reuse: false,
        },
        Kind::Jest => RunnerFacts {
            native: false,
            own_node: false,
            slot: Slot::Batch,
            separate_pass: false,
            startup_reads: StartupReads::Observed,
            wake_globs: false,
            dormant_listing: false,
            closure_names_imports: false,
            takes_stored_results: true,
            missing_imports_block_reuse: false,
        },
    }
}

/// One runner in one place, for a question that both of them answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::assembly) struct At {
    /// None: a trusted command.
    pub runner: Option<Kind>,
    pub place: Place,
}
#[cfg_attr(not(test), expect(dead_code))]
impl At {
    fn asks(self, fact: impl Fn(&RunnerFacts) -> bool) -> bool {
        self.runner.is_some_and(|kind| fact(&runner(kind)))
    }
    pub fn slot(self) -> Slot {
        let own = || self.runner.map_or(Slot::None, |kind| runner(kind).slot);
        self.place.facts().slot.unwrap_or_else(own)
    }
    pub fn startup_reads(self) -> StartupReads {
        let own = || (self.runner).map_or(StartupReads::Never, |kind| runner(kind).startup_reads);
        self.place.facts().startup_reads.unwrap_or_else(own)
    }
    /// A container has its own Node, whatever the project names.
    pub fn own_node(self) -> bool {
        self.place.facts().needs_node && self.asks(|r| r.own_node)
    }
    /// Only for what a machine would run once it is awake.
    pub fn dormant_listing(self) -> bool {
        self.place.facts().routable != Routable::No && self.asks(|r| r.dormant_listing)
    }
    pub fn takes_stored_results(self) -> bool {
        self.place.facts().takes_stored_results && self.asks(|r| r.takes_stored_results)
    }
}

impl Spec {
    /// As the project is configured. A machine can run it instead: what runs
    /// now is [`Host::place`].
    pub(in crate::assembly) fn at(&self) -> At {
        let place = match self {
            Self::Js(..) => Place::JsHere,
            Self::Pytest(_) => Place::PytestHere,
            Self::Container(..) => Place::Container,
            Self::Process(_) => Place::Process,
        };
        At {
            runner: self.kind().map(kind),
            place,
        }
    }
}
impl Host {
    /// None: a failed runner has no session, so it is nowhere.
    #[cfg_attr(not(test), expect(dead_code))]
    pub(in crate::assembly) fn place(&self) -> Option<Place> {
        Some(match self {
            Self::Js(_) => Place::JsHere,
            Self::Routed(host) if host.native.is_none() => Place::JsRouted,
            Self::Routed(_) => Place::PytestRouted,
            Self::Pytest(_) => Place::PytestHere,
            Self::Container(_) => Place::Container,
            Self::Process(_) => Place::Process,
            Self::Failed => return None,
        })
    }
}

#[cfg(test)]
pub(super) mod tests;
