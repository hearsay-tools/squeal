use super::{guest::record, mock::Mock};
use squeal_json::{Value, object};
use squeal_remote::{
    provider::{RemoteMachineProvider, Sharing},
    providers::{
        http::Trust,
        proxmox::{ProxmoxProvider, ProxmoxSettings},
    },
    settings::{LaneStart, OnSlowDisk},
};

#[test]
fn provider_reuses_registry_validation_and_template_digest() {
    let policy = ProxmoxProvider.traits();
    assert_eq!(policy.kind, "proxmox");
    assert_eq!(policy.sharing, Sharing::Always);
    assert_eq!(policy.start, LaneStart::OnDemand);
    assert_eq!(policy.on_slow_disk, OnSlowDisk::Warn);
    assert!(!policy.replace_on_slow_disk);
    let p = Mock::new(|_| unreachable!());
    let mut base = p.config();
    base.insert("bootstrap", Value::Null);
    let hash = (policy.template)(&base);
    assert_eq!(hash.len(), 64);
    for (key, value) in [
        ("tls", Value::Null),
        ("sleep", "stop".into()),
        ("tokenId", Value::Null),
        ("proxyEnv", "ROUTE".into()),
        ("sshKeyPath", "~/key".into()),
        ("sshUser", "ubuntu".into()),
        ("guestType", "qemu".into()),
        ("clone", "linked".into()),
        ("storage", Value::Null),
        ("bootstrap", "git-bundle".into()),
        ("apiUrl", format!("{}/", p.url).into()),
    ] {
        let mut c = base.clone();
        c.insert(key, value);
        assert_eq!(hash, (policy.template)(&c));
    }
    for (key, value) in [
        ("template", Value::Int(901)),
        ("pool", "other".into()),
        ("guestType", "lxc".into()),
        ("cores", 8.into()),
        ("memoryMb", 4096.into()),
        ("diskGb", 30.into()),
        ("clone", "full".into()),
        ("cpu", "host".into()),
        ("sshUser", "dev".into()),
        ("pveNode", "pve3".into()),
        ("apiUrl", "https://other".into()),
        ("bootstrap", "tree-sync".into()),
    ] {
        let mut c = base.clone();
        c.insert(key, value);
        assert_ne!(hash, (policy.template)(&c));
    }
    for (key, value) in [
        ("apiUrl", "http://example".into()),
        ("nodeBin", "node".into()),
        ("tokenId", "bad".into()),
        ("template", 99.into()),
        ("storage", "store".into()),
        ("ipFilter", "1.2.3.4/33".into()),
        ("sshJumpHost", "-oX".into()),
        ("tls", object! {"insecure"=>false}),
        ("tls", object! {"fingerprint"=>"01:23"}),
        ("tls", object! {"caFile"=>"ca","serverName"=>"-bad"}),
    ] {
        let mut c = base.clone();
        c.insert(key, value);
        assert!(ProxmoxSettings::new(&c, &p.env()).is_err());
    }
}

#[test]
fn settings_fill_guest_defaults_expand_home_and_normalize_pin() {
    let p = Mock::new(|_| unreachable!());
    let mut c = p.config();
    let env = p.env();
    c.insert("bootstrap", Value::Null);
    c.insert("sshKeyPath", "~/key");
    c.insert("tls", Value::Null);
    let vm = ProxmoxSettings::new(&c, &env).unwrap();
    assert!(matches!(vm.load_trust(&env).unwrap(), Trust::System));
    assert_eq!(vm.ssh_user, "ubuntu");
    assert_eq!(vm.sleep, "hibernate");
    assert_eq!(vm.bootstrap, "git-bundle");
    assert_eq!(vm.ssh_key_path.unwrap(), env.home().join("key"));
    c.insert("guestType", "lxc");
    c.insert("tls", object! {"fingerprint"=>"ab".repeat(32)});
    let ct = ProxmoxSettings::new(&c, &env).unwrap();
    assert_eq!(ct.ssh_user, "root");
    assert_eq!(ct.sleep, "stop");
    assert!(
        matches!(ct.load_trust(&env).unwrap(),Trust::Fingerprint{sha256_colon_hex} if sha256_colon_hex==["AB";32].join(":"))
    );
    for (key, value) in [
        ("sleep", "pause"),
        ("sleep", "hibernate"),
        ("cpu", "host"),
        ("sshPublicKeyPath", "~/key.pub"),
    ] {
        let mut bad = c.clone();
        bad.insert(key, value);
        assert!(ProxmoxSettings::new(&bad, &env).is_err());
    }
}

#[test]
fn reattach_defers_missing_ca_proxy_and_unusable_state_failures() {
    let p = Mock::new(|_| unreachable!());
    let env = p.env();
    let mut c = p.config();
    let mut r = record(&p, &env, "qemu");
    c.insert("proxyEnv", "NOT_SET");
    let error = |r: &_, c: &_| {
        ProxmoxProvider
            .reattach(r, c, &env)
            .sleep()
            .unwrap_err()
            .to_string()
    };
    assert!(error(&r, &c).contains("NOT_SET"));
    c.insert("tls", object! {"caFile"=>"~/absent.pem"});
    assert!(error(&r, &c).contains("absent.pem"));
    r.state = None;
    assert!(error(&r, &c).contains("record names no Proxmox guest"));
    assert!(p.received().is_empty());
}
