//! Engine observations kept out of the offline fixture shared with daemon_service.
use super::*;

/// What the first run read. Its result is stored, or refused and run again.
pub(super) fn learned(e: &mut WorktreeEngine, stored: bool) -> squeal_json::Value {
    let mut observation = None;
    until(|| {
        e.step(0, 1000).unwrap();
        assert!(e.control().problem.is_none(), "{:?}", e.status());
        let Some((id, write)) = e.pending() else {
            return false;
        };
        if let Write::Results(batch) = write {
            assert_eq!(batch.end, End::Completed, "{batch:?}");
            let decision = if stored {
                Decision::Accepted
            } else {
                Decision::Stale
            };
            assert_eq!(batch.files[0].decision, decision, "{batch:?}");
            assert_eq!(batch.files[0].states.is_empty(), !stored);
            let raw = e.pending_kit_report().unwrap();
            assert_eq!(raw["end"], "completed");
            let learned = e.learned().unwrap();
            assert_eq!(raw["observed"], learned["observed"]);
            observation = Some(learned.clone());
        }
        e.ack(id).unwrap();
        observation.is_some()
    });
    observation.unwrap()
}

#[derive(Default)]
pub(super) struct Walk {
    pub file: Vec<String>,
    pub project: Vec<String>,
}

pub(super) fn inventory_paths(e: &mut WorktreeEngine, path: &str) -> Walk {
    let mut paths = Walk::default();
    until(|| {
        e.step(0, 1000).unwrap();
        assert!(e.control().problem.is_none(), "{:?}", e.status());
        let Some((token, write)) = e.pending() else {
            return false;
        };
        let inventory = matches!(write, Write::Inventory(_));
        if let Write::Inventory(index) = write {
            let file = e.inventory_files().find(|f| f.path == path).unwrap();
            paths.project = index.projects["py"].walk_files(e.ledger()).unwrap();
            paths.file = index
                .get(e.ledger(), &file)
                .unwrap()
                .closure_paths(e.ledger())
                .unwrap();
        }
        e.ack(token).unwrap();
        inventory
    });
    paths
}

pub(super) fn restart(t: &Scratch, observed: squeal_json::Value) -> WorktreeEngine {
    let seed = Seed {
        observed: Some(observed),
        ..Seed::default()
    };
    let mut e = WorktreeEngine::start(native::registration(t), seed, 0).unwrap();
    e.enable_kit();
    e
}
