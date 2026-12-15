use squeal_remote::providers::{PROVIDER_KINDS, provider_of};

#[test]
fn built_ins_match_the_settings_and_keep_diagnostic_order() {
    assert_eq!(PROVIDER_KINDS, ["ssh", "command", "agent37", "proxmox"]);
    for &kind in PROVIDER_KINDS {
        assert_eq!(provider_of(kind).unwrap().traits().kind, kind);
    }
    assert!(provider_of("constructor").is_none());
}
