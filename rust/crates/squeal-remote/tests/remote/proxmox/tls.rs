use super::mock::Mock;
use squeal_json::object;
use squeal_remote::providers::{proxmox::ProxmoxApi, proxy::LocalError};

#[test]
fn pin_checked_before_http() {
    let pve = Mock::new(|_| Mock::ok("100"));
    let env = pve.env();
    let mut config = pve.config();
    config.insert("tls", object! {"fingerprint" => "00".repeat(32)});
    let error = ProxmoxApi::new(&config, &env)
        .unwrap()
        .next_id(None, None)
        .unwrap_err();
    assert!(matches!(
        error.downcast_ref::<LocalError>(),
        Some(LocalError::FingerprintMismatch { .. })
    ));
    assert!(error.to_string().contains("nothing was sent"));
    config.insert("tls", object! {"fingerprint" => pve.pin.as_str()});
    assert_eq!(
        ProxmoxApi::new(&config, &env)
            .unwrap()
            .next_id(None, None)
            .unwrap(),
        100
    );
    assert_eq!(pve.received().len(), 1);
    assert!(pve.received()[0].contains("Authorization: PVEAPIToken=test@pve!runner=FAKEsecret"));
}

#[test]
fn private_ca_requires_matching_server_name_and_system_rejects_it() {
    let pve = Mock::new(|_| Mock::ok(r#""100""#));
    let mut c = pve.config();
    let get = |c: &_| ProxmoxApi::new(c, &pve.env()).unwrap().next_id(None, None);
    for (tls, expected) in [
        (squeal_json::Value::Null, "certificate"),
        (object! {"caFile"=>"~/ca.pem"}, "ALTNAME"),
        (
            object! {"caFile"=>"ca.pem","serverName"=>"other"},
            "ALTNAME",
        ),
        (
            object! {"caFile"=>"absent.pem"},
            "absent.pem cannot be read (ENOENT)",
        ),
    ] {
        c.insert("tls", tls);
        assert!(get(&c).unwrap_err().to_string().contains(expected));
    }
    c.insert("tls", object! {"caFile"=>"~/ca.pem","serverName"=>"pve2"});
    assert_eq!(get(&c).unwrap(), 100);
    c.insert("tls", object! {"insecure"=>true});
    assert_eq!(get(&c).unwrap(), 100);
    assert_eq!(pve.received().len(), 2);
}

#[test]
fn direct_missing_credentials_fail_before_connection_and_reflections_are_scrubbed() {
    let pve = Mock::new(|_| {
        Mock::reply(
            "401 FAKEsecret",
            r#"{"errors":{"vmid":"FAKEsecret"},"message":"no FAKEsecret"}"#,
        )
    });
    let mut c = pve.config();
    let get = |c: &_, env: &_| {
        ProxmoxApi::new(c, env)
            .unwrap()
            .next_id(None, None)
            .unwrap_err()
    };
    let error = get(&c, &pve.env());
    assert!(error.to_string().contains("401: [redacted]; no [redacted]"));
    assert!(!format!("{error:?}").contains("FAKEsecret"));
    assert!(
        get(&c, &pve.vars(&[]))
            .to_string()
            .contains("PROXMOX_TOKEN_SECRET")
    );
    c.insert("tokenId", squeal_json::Value::Null);
    assert!(get(&c, &pve.env()).to_string().contains("tokenId"));
    assert_eq!(pve.received().len(), 1);
}
