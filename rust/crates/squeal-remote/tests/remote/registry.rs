use squeal_remote::{provider::MachineRecord, registry::*};
const OLD: &str = r#"{"provider":"agent37","id":"box","worktreeId":"w","worktreeRoot":"/repo","repositoryKey":"repo","destination":"host","sshArgs":[],"places":{"future":1},"capabilities":{},"state":{"region":"eu","type":"vm"},"status":"sleeping","createdAt":1,"lastUsedAt":2,"extra":"\ud800"}"#;
#[test]
fn legacy_defaults_are_appended_without_touching_original_fields() {
    let record = machine();
    assert_eq!(record.template, "eu/vm");
    assert_eq!(record.last_worktree_id, "w");
    assert_eq!(record.lease.as_ref().unwrap().scope, "");
    let expected = format!(
        r#"{},"template":"eu/vm","lastWorktreeId":"w","lease":{{"worktreeId":"w","worktreeRoot":"/repo","scope":"","leaseSeenAt":2}}}}"#,
        OLD.trim_end_matches('}')
    );
    assert_eq!(squeal_json::to_string(&record_json(&record)), expected);
}
fn machine() -> MachineRecord {
    with_defaults(&squeal_json::parse(OLD).unwrap()).unwrap()
}
#[path = "registry/compat.rs"]
mod compat;
#[path = "registry/leases.rs"]
mod leases;
#[path = "registry/prune.rs"]
mod prune;
#[path = "registry/share.rs"]
mod share;
#[path = "registry/slots.rs"]
mod slots;
#[path = "registry/store.rs"]
mod store;
