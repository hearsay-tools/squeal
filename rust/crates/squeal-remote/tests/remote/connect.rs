use squeal_remote::connect::*;

#[test]
fn slots_are_not_sole_trees() {
    let repo = repository_tree_dir("cache", "abc");
    assert_eq!(repo, "cache/squeal/trees/repo-ba7816bf8f01cfea");
    let slot = slot_tree_dir("cache", "abc", 2);
    assert_eq!(slot, format!("{repo}-slot-2"));
    assert!(is_slot_tree(&slot));
    assert!(!is_slot_tree(&format!("{slot}/root")));
}
#[path = "connect/prune.rs"]
mod prune;
