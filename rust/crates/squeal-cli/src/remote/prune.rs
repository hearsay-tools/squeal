//! Report each confirmed outcome before starting the next provider call.
use crate::Io;
use squeal_json::number;
use squeal_remote::{
    lease::is_slot,
    presence::machine_scope,
    provider::MachineRecord,
    providers::provider_arc,
    prune::{Outcome, PruneOptions, prune_removed_worktrees, registry_path},
    prune_unused::cause_text,
};
use squeal_worktree::WorktreeEnv;

fn report(io: &mut Io<'_>, m: &MachineRecord, outcome: &Outcome) {
    let slot = is_slot(m);
    let root = &m.worktree_root;
    let what = |cause| {
        let cause = cause_text(cause, &root.to_string_lossy());
        if slot {
            let index = m.slot_index.map(number).unwrap_or_else(|| "?".into());
            let pool = m
                .pool
                .as_ref()
                .map_or_else(|| "?".into(), ToString::to_string);
            format!("lease slot {index} of pool {pool} {cause}")
        } else {
            format!("{} ({}) {cause}", m.id, m.provider)
        }
    };
    match outcome {
        Outcome::Failed(cause, why) => {
            let _ = writeln!(
                io.stderr,
                "{}: not released, still tracked: {why}",
                what(*cause)
            );
        }
        Outcome::Kept(why) => {
            let _ = writeln!(
                io.stdout,
                "kept {} ({}) of worktree {root}: {why}",
                m.id, m.provider
            );
        }
        Outcome::Released(cause) | Outcome::WouldRelease(cause) => {
            let verb = match (slot, matches!(outcome, Outcome::Released(_))) {
                (true, true) => "removed",
                (true, false) => "would remove",
                (false, true) => "released",
                (false, false) => "would release",
            };
            let foreign = m
                .scope
                .as_ref()
                .filter(|s| *s != machine_scope())
                .map(|s| format!(" (recorded in {s})"))
                .unwrap_or_default();
            let _ = writeln!(io.stdout, "{verb} {}{foreign}", what(*cause));
        }
    }
}

pub(super) fn run(io: &mut Io<'_>, env: WorktreeEnv, dry_run: bool) -> u8 {
    let path = registry_path(&env);
    let now = io.now as i64;
    let live = |root: &std::path::Path| super::owner::daemon_liveness(root, now);
    let options = PruneOptions {
        dry_run,
        now: Some(now),
        daemon_live: Some(&live),
        ..Default::default()
    };
    let result =
        prune_removed_worktrees(env.into(), options, provider_arc, |m, o| report(io, m, o));
    let result = match result {
        Ok(result) if result.problem.is_none() => result,
        other => {
            let why = match other {
                Ok(r) => r.problem.unwrap(),
                Err(e) => e.to_string(),
            };
            let _ = writeln!(io.stderr, "squeal pools: {} {why}", path.display());
            return 1;
        }
    };
    if result.gone == 0 && result.unused == 0 && result.slots == 0 {
        let _ = writeln!(
            io.stdout,
            "No tracked remote machine has a removed worktree or is unused."
        );
    }
    u8::from(
        result
            .outcomes
            .iter()
            .any(|(_, o)| matches!(o, Outcome::Failed(..))),
    )
}
