use super::*;
use squeal_json::{Object, Value, object, parse};
use squeal_remote::{presence::*, provider::*};

#[test]
fn sharing_templates_and_defaults_come_from_the_provider() {
    use {LaneStart::*, OnSlowDisk::*, Sharing::*};
    for (kind, sharing, start, slow, replace) in [
        ("ssh", Never, Eager, Warn, false),
        ("command", WhenSleepsOnIdle, Eager, Warn, true),
        ("agent37", Always, OnDemand, Refuse, true),
        ("proxmox", Always, OnDemand, Warn, false),
    ] {
        let p = provider_of(kind).unwrap();
        assert_eq!(
            (p.sharing, p.start, p.on_slow_disk, p.replace_on_slow_disk),
            (sharing, start, slow, replace)
        );
        for sleep_on_idle in [false, true] {
            assert_eq!(
                shareable(
                    kind,
                    MachineCapabilities {
                        sleep_on_idle,
                        ..STATIC_CAPABILITIES
                    }
                ),
                sharing == Always || (sharing == WhenSleepsOnIdle && sleep_on_idle)
            );
        }
        assert_eq!(
            disk_check_defaults(kind),
            DiskCheck {
                enabled: true,
                max_write_ms: 10.,
                on_slow_disk: slow
            }
        );
    }
    let cfg = |kind, s| machine_template(kind, parse(s).unwrap().as_object().unwrap());
    assert_eq!(cfg("agent37", "{}"), "eu/vm");
    assert_eq!(cfg("agent37", r#"{"region":"us","type":"gpu"}"#), "us/gpu");
    assert_eq!(cfg("agent37", r#"{"template":"mine"}"#), "mine");
    assert_eq!(
        cfg("command", r#"{"acquire":["./up.sh","--size","l"]}"#),
        "a3f7427eb1d2c8d9fdc53b2ef89873e1cbf60868aa2f724598d9a6f93adfaf5b"
    );
    for kind in ["ssh", "nobody"] {
        assert_eq!(cfg(kind, "{}"), "");
        assert!(!shareable(kind, STATIC_CAPABILITIES));
    }
    let state = object! {"region"=>"us","id"=>"x"};
    assert_eq!(template_from_state("agent37", Some(&state)), "us/vm");
    assert_eq!(template_from_state("agent37", Some(&Value::Null)), "");
    assert_eq!(template_from_state("command", Some(&state)), "");
    let vendor = ProviderTraits {
        kind: "vendorx",
        sharing: Always,
        start: OnDemand,
        on_slow_disk: Refuse,
        replace_on_slow_disk: false,
        validate: |_| Ok(()),
        template: |c| {
            format!(
                "vx/{}",
                c.get("size").and_then(Value::as_str).unwrap_or("s")
            )
        },
        template_from_state: |v| format!("vx/{}", v["size"].as_str().unwrap()).into(),
    };
    assert!(vendor.shareable(STATIC_CAPABILITIES));
    assert_eq!(
        (vendor.template)(&Object::from_iter([("size", "xl")])),
        "vx/xl"
    );
    assert_eq!((vendor.template_from_state)(&object! {"size"=>"m"}), "vx/m");
    assert_eq!(vendor.start, OnDemand);
    assert_eq!(vendor.disk_check_defaults().on_slow_disk, Refuse);
}

#[test]
fn configs_override_places_and_validate_in_order() {
    let ok = parse_settings(
        r#"{"repositories":{
        "ssh":{"target":"old","providerConfig":{"target":"me@host","args":["-p","2222"]}},
        "cmd":{"provider":"command","cache":"/srv/cache","providerConfig":{"acquire":["/bin/lan-up"],"sleep":["/bin/sleep","now"]}},
        "cloud":{"provider":"agent37","providerConfig":{"apiBaseUrl":"http://[::1]:8000","template":"test@2","type":"default","region":"us"}},
        "guest":{"provider":"proxmox","providerConfig":{"apiUrl":"https://pve:8006/","pveNode":"pve2","template":100,"pool":"test","tls":{"caFile":"a","serverName":"pve2"}}}
    }}"#,
    );
    assert!(ok.problems.is_empty(), "{:?}", ok.problems);
    let r = &ok.repositories;
    assert_eq!(r["ssh"].label(), "me@host");
    assert_eq!(
        Value::Object(r["ssh"].provider_config.clone()),
        object! {"node"=>"node","cache"=>".squeal-remote","target"=>"me@host","args"=>vec!["-p","2222"]}
    );
    assert_eq!(r["cmd"].label(), "command");
    assert_eq!(r["cmd"].cache, "/srv/cache");
    assert!(r["cmd"].target.is_none());
    assert_eq!(
        machine_template("proxmox", &r["guest"].provider_config),
        "0f6bd5a9747dd583cb6d9c2944f1cbc214f09ae3dfc2df62582517e7eec282bb"
    );
    for (key, fields, why) in [
        ("cmd", r#""acquire":"up""#, "acquire"),
        ("cmd", r#""extra":1"#, "unknown key"),
        ("cmd", r#""sleep":[""]"#, "sleep"),
        ("cmd", r#""wake":["\u0000"]"#, "wake"),
        ("cmd", r#""timeoutMs":0"#, "timeoutMs"),
        ("cloud", r#""region":"eu""#, "gVisor"),
        ("cloud", r#""apiKeyEnv":"sk_secret""#, "apiKeyEnv"),
        ("cloud", r#""vcpu":0"#, "vcpu"),
        ("cloud", r#""autoSleepMinutes":4"#, "autoSleepMinutes"),
        ("cloud", r#""tunnelHostTemplate":"x""#, "tunnelHostTemplate"),
        (
            "cloud",
            r#""proxy":"http://user:pass@example.com""#,
            "proxy",
        ),
        ("cloud", r#""proxyEnv":"ABC","proxy":false"#, "both"),
        ("guest", r#""proxy":false"#, "tokenId"),
        ("guest", r#""tls":{"fingerprint":"123"}"#, "fingerprint"),
        ("guest", r#""apiUrl":"https://pve:65536""#, "apiUrl"),
        ("guest", r#""apiUrl":"https://pve?q""#, "apiUrl"),
        ("guest", r#""memoryMb":511"#, "memoryMb"),
        ("guest", r#""storage":"disk""#, "clone"),
        ("guest", r#""guestType":"lxc","sleep":"pause""#, "sleep"),
        ("guest", r#""ipFilter":"1.0.0.0/33""#, "ipFilter"),
    ] {
        let l = &r[key];
        let mut cfg = l.provider_config.clone();
        for (k, v) in parse(&format!("{{{fields}}}"))
            .unwrap()
            .as_object()
            .unwrap()
            .iter()
        {
            cfg.insert(k, v.clone());
        }
        let why_found = (provider_of(&l.provider).unwrap().validate)(&cfg).unwrap_err();
        assert!(why_found.contains(why), "{why_found}");
        assert!(!why_found.contains("pass@"));
    }
}

#[test]
fn worktree_presence_keeps_dangling_links_and_does_not_guess() {
    let t = tempfile::tempdir().unwrap();
    let p = t.path().join("link");
    assert_eq!(worktree_presence(&p), WorktreePresence::Gone);
    assert_eq!(scope_at("host", &p), "host");
    symlink("mnt:[99]", &p).unwrap();
    assert_eq!(scope_at("host", &p), "host mnt:[99]");
    assert_eq!(worktree_presence(&p), WorktreePresence::Present);
    let file = t.path().join("file");
    fs::write(&file, "x").unwrap();
    assert_eq!(worktree_presence(&file.join("x")), WorktreePresence::Gone);
    let cycle = t.path().join("cycle");
    symlink("cycle", &cycle).unwrap();
    assert_eq!(
        worktree_presence(&cycle.join("x")),
        WorktreePresence::Unknown
    );
    assert!(!machine_scope().is_empty());
}

#[test]
fn new_record_holds_a_scoped_lease_and_pool_but_is_not_a_slot() {
    use std::sync::atomic::AtomicBool;
    struct TestMachine {
        state: Value,
        ssh: SshTarget,
        places: RemotePlaces,
    }
    impl RemoteMachine for TestMachine {
        fn id(&self) -> &str {
            "vm:1"
        }
        fn provider(&self) -> &str {
            "agent37"
        }
        fn ssh(&self) -> &SshTarget {
            &self.ssh
        }
        fn places(&self) -> &RemotePlaces {
            &self.places
        }
        fn capabilities(&self) -> MachineCapabilities {
            STATIC_CAPABILITIES
        }
        fn state(&self) -> Option<&Value> {
            Some(&self.state)
        }
        fn wake(&mut self, _: Option<&AtomicBool>) -> MachineResult<Option<SshTarget>> {
            Err(MachineGone("deleted".into()).into())
        }
        fn sleep(&mut self) -> MachineResult<()> {
            Ok(())
        }
        fn release(&mut self, _: ReleaseReason, _: Option<&AtomicBool>) -> MachineResult<()> {
            Ok(())
        }
    }
    let mut machine = TestMachine {
        state: object! {"region"=>"us"},
        ssh: SshTarget {
            destination: "vm".into(),
            args: vec!["-4".into()],
            ..Default::default()
        },
        places: RemotePlaces::default(),
    };
    let tmp = tempfile::tempdir().unwrap();
    let env = worktree(tmp.path());
    let req = MachineRequest {
        repository_key: "repo",
        worktree_id: "id",
        common_dir: tmp.path(),
        remote_urls: &[],
        node_version: "v22.19.0",
        log: std::sync::Arc::new(|_| {}),
        env: &env,
        cancelled: None,
        claimed: None,
        pool: Some("cloud"),
        slot_index: Some(2),
    };
    let mut r = record_of(&machine, &req, 42, None);
    assert_eq!(r.pool.as_ref().and_then(|s| s.as_str()), Some("cloud"));
    assert_eq!(r.slot_index, None);
    assert_eq!(r.worktree_root, env.root().to_str().unwrap());
    assert_eq!(
        r.scope.as_ref().and_then(|s| s.as_str()),
        Some(machine_scope())
    );
    assert_eq!(r.status, MachineStatus::Awake);
    assert_eq!(
        (r.created_at, r.last_used_at, r.detached_at),
        (42., 42., None)
    );
    assert_eq!(r.last_worktree_id, "id");
    assert_eq!(
        r.lease,
        Some(MachineLease {
            worktree_id: "id".into(),
            worktree_root: env.root().to_str().unwrap().into(),
            scope: machine_scope().into(),
            lease_seen_at: 42.,
        })
    );
    assert_eq!(r.ssh_args, ["-4"]);
    assert_eq!(r.state.as_ref(), machine.state());
    assert_eq!(r.template, "us/vm");
    assert_eq!(
        record_of(&machine, &req, 43, Some("named")).template,
        "named"
    );
    let s =
        parse_settings(r#"{"pools":{"cloud":{"provider":"agent37"},"other":{"target":"box"}}}"#);
    assert_eq!(
        s.machine_lane_of(&r).unwrap().name.as_deref(),
        Some("cloud")
    );
    for pool in ["other", "missing"] {
        r.pool = Some(pool.into());
        assert_eq!(s.machine_lane_of(&r), None);
    }
    assert!(machine.wake(None).unwrap_err().is::<MachineGone>());
}
