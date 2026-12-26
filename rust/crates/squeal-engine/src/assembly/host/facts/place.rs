//! The place table: what a host answers by its form (032 D17).
use super::{Slot, StartupReads};

/// Where a runner's tests run, by the form of its host.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::assembly) enum Place {
    JsHere,
    JsRouted,
    PytestHere,
    PytestRouted,
    Container,
    /// A trusted command. It has no [`Kind`], so this table answers for it alone.
    Process,
}

/// What a run in this place can be told.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::assembly) enum Cancel {
    /// Any cause, and a receipt says whether the run was found.
    AnyCause,
    /// A stop, and it has arrived when the call returns.
    Stop,
    /// A stop. Whether it arrived is known when the run comes back.
    StopHandedOff,
}

/// Who says that the install behind a finished run is the published one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::assembly) enum ProducerProof {
    /// The session that ran it.
    Session,
    /// The lane, for each file.
    Lane,
    /// Its worker, asked again after each run.
    PerRun,
    /// Nobody: a command has no install.
    None,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::assembly) enum LossOwner {
    Engine,
    Lane,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::assembly) enum Evidence {
    Here,
    /// The report says of each file where it ran. It can be here.
    PerFile,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::assembly) enum Routable {
    Yes,
    /// If a machine of the stack lists pytest among its runners.
    WithPython,
    No,
}

#[cfg_attr(not(test), expect(dead_code))]
pub(in crate::assembly) struct PlaceFacts {
    pub cancel: Cancel,
    pub producer_proof: ProducerProof,
    /// Who starts the host again after a loss.
    pub loss_owner: LossOwner,
    /// While a machine is configured, a failed part starts with the next
    /// listing, and not as a failed slot that is tried again here.
    pub starts_with_machine: bool,
    /// A listing goes on from the walks of the one before.
    pub keeps_walks: bool,
    /// It can list only the tests that an edit names.
    pub partial_listing: bool,
    /// Nothing runs or lists beside its run.
    pub exclusive: bool,
    /// The worktree's Node, and with it `node_modules`.
    pub needs_node: bool,
    /// Comparing the publication answers a refresh, without a new listing.
    pub confirms_refresh: bool,
    /// The same for the compact status, while a machine is bound.
    pub compares_routed: bool,
    /// A reader can wait for the listing that is under way.
    pub joins_discovery: bool,
    /// What a first look at new inputs finds need not be listed again.
    pub first_look: bool,
    pub evidence: Evidence,
    pub routable: Routable,
    /// Here a file can start with a stored result: another worktree's, or its own
    /// of an earlier state. The key of a machine's Python
    /// or of a command does not name the install of the run (032-736). JS on a
    /// machine does once its lane has shown its install: not this cell's to say
    /// (032-663).
    pub takes_stored_results: bool,
    /// A run that crashed before its first file is stored as unknown.
    pub records_empty_crash: bool,
    /// Its host writes in the run's log directory until it has ended.
    pub host_logs: bool,
    /// The place's own answers. None: the runner's.
    pub slot: Option<Slot>,
    pub startup_reads: Option<StartupReads>,
}

impl Place {
    /// Before a retry there is no live host to ask. Use the place the
    /// configured machine will start, even while it cannot be reached.
    pub(in crate::assembly) fn with_machine(self, python: bool) -> Self {
        match self {
            Self::JsHere => Self::JsRouted,
            Self::PytestHere if python => Self::PytestRouted,
            other => other,
        }
    }

    pub fn facts(self) -> PlaceFacts {
        match self {
            Self::JsHere => PlaceFacts {
                cancel: Cancel::AnyCause,
                producer_proof: ProducerProof::Session,
                loss_owner: LossOwner::Engine,
                starts_with_machine: true,
                keeps_walks: true,
                partial_listing: true,
                exclusive: false,
                needs_node: true,
                confirms_refresh: true,
                compares_routed: false,
                joins_discovery: true,
                first_look: true,
                evidence: Evidence::Here,
                routable: Routable::Yes,
                takes_stored_results: true,
                records_empty_crash: true,
                host_logs: true,
                slot: None,
                startup_reads: None,
            },
            Self::JsRouted => PlaceFacts {
                cancel: Cancel::StopHandedOff,
                producer_proof: ProducerProof::Lane,
                loss_owner: LossOwner::Lane,
                starts_with_machine: true,
                keeps_walks: true,
                partial_listing: true,
                exclusive: false,
                needs_node: true,
                confirms_refresh: false,
                compares_routed: true,
                joins_discovery: true,
                first_look: true,
                evidence: Evidence::PerFile,
                routable: Routable::Yes,
                takes_stored_results: false,
                records_empty_crash: false,
                host_logs: true,
                slot: None,
                startup_reads: None,
            },
            Self::PytestHere => PlaceFacts {
                cancel: Cancel::Stop,
                producer_proof: ProducerProof::PerRun,
                loss_owner: LossOwner::Engine,
                starts_with_machine: false,
                keeps_walks: false,
                partial_listing: false,
                exclusive: false,
                needs_node: false,
                confirms_refresh: false,
                compares_routed: false,
                joins_discovery: false,
                first_look: false,
                evidence: Evidence::Here,
                routable: Routable::WithPython,
                takes_stored_results: true,
                records_empty_crash: false,
                host_logs: false,
                slot: None,
                startup_reads: None,
            },
            Self::PytestRouted => PlaceFacts {
                cancel: Cancel::StopHandedOff,
                producer_proof: ProducerProof::Lane,
                loss_owner: LossOwner::Lane,
                starts_with_machine: true,
                keeps_walks: false,
                partial_listing: false,
                exclusive: false,
                needs_node: false,
                confirms_refresh: false,
                compares_routed: false,
                joins_discovery: false,
                first_look: false,
                evidence: Evidence::PerFile,
                routable: Routable::WithPython,
                takes_stored_results: false,
                records_empty_crash: false,
                host_logs: true,
                slot: None,
                startup_reads: None,
            },
            Self::Container => PlaceFacts {
                cancel: Cancel::Stop,
                producer_proof: ProducerProof::PerRun,
                loss_owner: LossOwner::Engine,
                starts_with_machine: false,
                keeps_walks: false,
                partial_listing: false,
                exclusive: true,
                needs_node: false,
                confirms_refresh: false,
                compares_routed: false,
                joins_discovery: false,
                first_look: false,
                evidence: Evidence::Here,
                routable: Routable::No,
                takes_stored_results: true,
                records_empty_crash: false,
                host_logs: false,
                slot: None,
                startup_reads: Some(StartupReads::Always),
            },
            Self::Process => PlaceFacts {
                cancel: Cancel::Stop,
                producer_proof: ProducerProof::None,
                loss_owner: LossOwner::Engine,
                starts_with_machine: false,
                keeps_walks: false,
                partial_listing: false,
                exclusive: false,
                needs_node: false,
                confirms_refresh: false,
                compares_routed: false,
                joins_discovery: false,
                first_look: false,
                evidence: Evidence::Here,
                routable: Routable::No,
                takes_stored_results: false,
                records_empty_crash: false,
                host_logs: false,
                slot: Some(Slot::One),
                startup_reads: Some(StartupReads::Never),
            },
        }
    }
}
