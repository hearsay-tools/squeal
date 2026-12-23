//! Shares follow actual registration: a root in conflict waits with its
//! readers, counts nothing while it waits and keeps them for its retry.

use squeal_daemon::host_pool::agent::Standing;

use crate::common::Runtime;
use crate::rig::*;

#[test]
fn a_conflicting_root_waits_with_unweighed_readers_and_keeps_them_for_its_retry() {
    let rt = Runtime::new("ac-conflict");
    let mut rig = Rig::new(Src::Tree, 4.0, 0.0);
    let mut first = rig.admit();
    rig.register(&first, &rt, config("w"));
    edit(&mut first, rig.now(), 2);
    rig.round();
    // The same worktree id with other settings: a conflict, not a share.
    let mut second = rig.admit();
    let mut other = config("w");
    other.host_slots = 14;
    assert_eq!(rig.register(&second, &rt, other), Standing::Conflict);
    edit(&mut second, rig.now(), 1);
    rig.round();
    assert_eq!(rig.weighed(), vec![("w".into(), 2)]);
    // Its waiting readers count nothing: the whole tree is the first's.
    rig.refresh();
    assert_eq!(cores(&rt, "w"), Some(4.0));
    // The first retires; the second registers at once with its own readers.
    rig.set(Some(1.0), None);
    drop(first);
    rig.round();
    assert_eq!(rig.agent.standing(second.root()), Some(Standing::Served));
    assert_eq!(rig.weighed(), vec![("w".into(), 1)]);
    rig.refresh();
    rig.refresh();
    assert_eq!(cores(&rt, "w"), Some(1.0));
}
