use super::mock::Mock;
use squeal_json::{Value, array, object};
use squeal_remote::providers::proxmox::{
    GuestType::{Lxc, Qemu},
    ProxmoxApi, ProxmoxTiming, pick_ip, root_disk_of, size_gb_of,
};
use std::{
    sync::atomic::AtomicBool,
    time::{Duration, Instant},
};

#[test]
fn disk_size_units_and_real_boot_device_only() {
    let cfg = object! {"bootdisk"=>"ide0","boot"=>"order=net0;ide1;scsi2;scsi0,other","net0"=>"nic","ide0"=>"media=cdrom","ide1"=>"cloudinit","scsi0"=>"size=1T","scsi2"=>"local:size,size=512M"};
    assert_eq!(root_disk_of(Qemu, &cfg), Some("scsi2"));
    assert_eq!(root_disk_of(Lxc, &cfg), Some("rootfs"));
    assert_eq!(
        root_disk_of(Qemu, &object! {"boot"=>"order=net0","net0"=>"nic"}),
        None
    );
    for (field, size) in [
        ("size=1048576k", Some(1.)),
        ("base,size=512M", Some(0.5)),
        ("size=1.5G,ssd=1", Some(1.5)),
        ("size=1T", Some(1024.)),
        ("size=1e2G", None),
        ("size=1GiB", None),
    ] {
        assert_eq!(size_gb_of(field), size);
    }
}

#[test]
fn usable_ipv4_by_filter_then_net0_then_first() {
    let list=Value::Array(["lo","docker0","br-3","veth0","eth1","eth0"].iter().enumerate().map(|(i,name)|object!{"name"=>*name,"inet"=>format!("127.1.1.1 169.254.1.2/16 10.1.{i}.1/24")}).collect());
    let config = object! {"net0"=>"name=eth0,bridge=vmbr0"};
    assert_eq!(pick_ip(Lxc, &list, None, &Value::Null), Some("10.1.4.1"));
    assert_eq!(pick_ip(Lxc, &list, None, &config), Some("10.1.5.1"));
    assert_eq!(
        pick_ip(Lxc, &list, Some("10.1.4.0/24"), &config),
        Some("10.1.4.1")
    );
    assert_eq!(pick_ip(Lxc, &list, Some("10.2.0.0/16"), &config), None);
    let vm = array![
        object! {"name"=>"eth1","ip-addresses"=>array![object!{"ip-address"=>"10.2.2.2"}]},
        object! {"name"=>"eth2","hardware-address"=>"aa:bb:00:11:22:ff","ip-addresses"=>array![object!{"ip-address"=>"fe80::1"},object!{"ip-address"=>"10.3.3.3"}]}
    ];
    assert_eq!(
        pick_ip(
            Qemu,
            &vm,
            None,
            &object! {"net0"=>"virtio=AA:BB:00:11:22:FF,bridge=1"}
        ),
        Some("10.3.3.3")
    );
}

#[test]
fn discovery_deadline_covers_config_and_its_pool_fallback() {
    for fallback in [false, true] {
        let p = Mock::new(move |r| {
            if fallback && r.contains("/config ") {
                return Mock::reply("403 forbidden", "");
            }
            std::thread::sleep(Duration::from_millis(650));
            Mock::ok("{}")
        });
        let api = ProxmoxApi::with_timing(
            &p.config(),
            &p.env(),
            ProxmoxTiming {
                qemu_ip_ms: 150,
                ..Default::default()
            },
        )
        .unwrap();
        let state = api.guest(100).unwrap();
        let start = Instant::now();
        let e = api.discover_ip(&state, None, None).unwrap_err();
        assert!(start.elapsed() < Duration::from_millis(550));
        assert!(
            e.to_string()
                .contains("within 150 ms (the API did not answer in time)")
        );
        assert!(!p.received().join("").contains("network-get-interfaces"));
    }
}

#[test]
fn fast_failure_on_cancel_and_auth_refusal() {
    let p = Mock::new(|_| Mock::reply("401 refused", ""));
    let api = ProxmoxApi::new(&p.config(), &p.env()).unwrap();
    let state = api.guest(100).unwrap();
    assert!(
        api.discover_ip(&state, None, Some(&AtomicBool::new(true)))
            .is_err()
    );
    assert!(
        api.discover_ip(&state, None, None)
            .unwrap_err()
            .to_string()
            .contains("401")
    );
    assert_eq!(p.received().len(), 1);
}

#[test]
fn discovery_timeout_names_the_guest_and_unsatisfied_filter() {
    let p = Mock::new(|_| Mock::ok(r#"[{"name":"eth0","inet":"10.2.0.1/24"}]"#));
    let mut c = p.config();
    c.insert("guestType", "lxc");
    c.insert("ipFilter", "10.1.0.0/16");
    let api = ProxmoxApi::with_timing(
        &c,
        &p.env(),
        ProxmoxTiming {
            lxc_ip_ms: 200,
            ip_poll_ms: (5, 50),
            ..Default::default()
        },
    )
    .unwrap();
    let state = api.guest(100).unwrap();
    let e = api
        .discover_ip(&state, Some(&Value::Null), None)
        .unwrap_err();
    assert!(e.to_string().contains(
        "lxc 100 on pve2 reported no IPv4 address inside ipFilter 10.1.0.0/16 within 200 ms"
    ));
}
