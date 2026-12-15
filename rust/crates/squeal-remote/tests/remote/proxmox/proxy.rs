use super::mock::Mock;
use squeal_json::{Value, object};
use squeal_remote::providers::proxmox::{ProxmoxApi, ProxmoxError};

#[test]
fn proxy_credentials_only_on_connect_and_placeholders_only_in_tunnel() {
    let p = Mock::start(true, |_| Mock::ok("100"));
    let mut c = p.config();
    c.insert("apiUrl", "https://pve2:8006/base/");
    c.insert("proxyEnv", "ROUTE");
    c.insert("tokenId", Value::Null);
    let proxy = p.url.replace("://", "://me:pass@");
    let env = p.vars(&[("ROUTE", &proxy), ("NO_PROXY", "*")]);
    let get = |c: &_, env: &_| ProxmoxApi::new(c, env).unwrap().next_id(None, None);
    assert!(get(&c, &p.env()).unwrap_err().to_string().contains("ROUTE"));
    c.insert("tls", object! {"fingerprint"=>"00".repeat(32)});
    assert!(
        get(&c, &env)
            .unwrap_err()
            .to_string()
            .contains("nothing was sent")
    );
    c.insert("tls", object! {"fingerprint"=>&p.pin});
    get(&c, &env).unwrap();
    c.insert("tokenId", "test@pve!runner");
    c.insert("tls", object! {"caFile"=>"~/ca.pem","serverName"=>"pve2"});
    get(&c, &env).unwrap();
    let calls = p.received();
    assert_eq!(calls.len(), 2);
    assert!(calls[0].starts_with("GET /base/api2/json/cluster/nextid "));
    assert!(calls[0].contains("PVEAPIToken=proxy@pve!placeholder=placeholder"));
    assert!(calls[1].contains("PVEAPIToken=test@pve!runner=placeholder"));
    assert!(!calls.join("").contains("Proxy-Authorization"));
    let tunnels = p.connects.lock().unwrap();
    assert_eq!(tunnels.len(), 3);
    for request in tunnels.iter() {
        assert!(request.starts_with("CONNECT pve2:8006 HTTP/1.1"));
        assert!(request.contains("Proxy-Authorization: Basic bWU6cGFzcw=="));
        assert!(!request.contains("PVEAPIToken"));
    }
}

#[test]
fn proxy_precedence_and_system_roots_from_environment() {
    let p = Mock::start(true, |_| Mock::ok("101"));
    let origin = Mock::new(|_| Mock::ok("100"));
    let mut c = origin.config();
    let get = |c: &_, env: &_| {
        ProxmoxApi::new(c, env)
            .unwrap()
            .next_id(None, None)
            .unwrap()
    };
    let env = p.vars(&[
        ("HTTPS_PROXY", &p.url),
        ("PROXMOX_TOKEN_SECRET", "secret"),
        ("NO_PROXY", "127.0.0.1"),
    ]);
    assert_eq!(get(&c, &env), 100);
    c.insert("proxy", &p.url);
    assert_eq!(get(&c, &env), 101);
    let file = p.dir.path().join("ca.pem");
    let env = p.vars(&[
        ("HTTPS_PROXY", &p.url),
        ("PROXMOX_TOKEN_SECRET", "secret"),
        ("SSL_CERT_FILE", file.to_str().unwrap()),
    ]);
    c.insert("proxy", false);
    assert_eq!(get(&c, &env), 100);
    c.insert("proxy", Value::Null);
    c.insert("tls", Value::Null);
    c.insert("apiUrl", "https://pve2:8006");
    assert_eq!(get(&c, &env), 101);
}

#[test]
fn inspecting_proxy_keeps_only_local_classes_even_in_debug() {
    for malformed in [true, false] {
        let p = Mock::start(true, move |_| {
            if malformed {
                "INJECTED not http\r\n\r\n".to_string()
            } else {
                Mock::reply(
                    "500 INJECTED already exists",
                    r#"{"message":"reflected-pass","errors":{"e":"FAKEsecret"}}"#,
                )
            }
        });
        let mut c = p.config();
        c.insert("apiUrl", "https://pve2");
        let proxy = p.url.replace("://", "://me:reflected-pass@");
        let env = p.vars(&[
            ("HTTPS_PROXY", &proxy),
            ("PROXMOX_TOKEN_SECRET", "FAKEsecret"),
        ]);
        let e = ProxmoxApi::new(&c, &env)
            .unwrap()
            .next_id(None, None)
            .unwrap_err();
        for text in ["INJECTED", "reflected-pass", "FAKEsecret"] {
            assert!(!format!("{e}{e:?}").contains(text));
        }
        if !malformed {
            assert_eq!(
                e.downcast_ref::<ProxmoxError>().unwrap().reason,
                "already exists"
            );
            assert!(e.to_string().contains("through proxy 127.0.0.1:"));
        }
    }
}

#[test]
fn proxy_refusal_and_stalled_connect_never_expose_credentials() {
    use squeal_remote::providers::proxmox::ProxmoxTiming;
    use std::{
        io::{Read, Write},
        net::TcpListener,
        sync::atomic::{AtomicBool, Ordering},
        time::Duration,
    };
    let p = Mock::new(|_| unreachable!());
    for (status, expected) in [(407, "407"), (0, "did not answer"), (1, "stopped")] {
        let proxy = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://me:password@{}", proxy.local_addr().unwrap());
        let env = p.vars(&[("HTTPS_PROXY", &url)]);
        let cancel = AtomicBool::new(false);
        let api = ProxmoxApi::with_timing(
            &p.config(),
            &env,
            ProxmoxTiming {
                call_ms: if status == 0 { 250 } else { 3000 },
                ..Default::default()
            },
        )
        .unwrap();
        std::thread::scope(|s| {
            let get = s.spawn(|| api.next_id(None, Some(&cancel)));
            proxy.set_nonblocking(true).unwrap();
            let started = std::time::Instant::now();
            let mut socket = loop {
                if let Ok((sock, _)) = proxy.accept() {
                    break sock;
                }
                assert!(started.elapsed() < Duration::from_secs(3));
                std::thread::sleep(Duration::from_millis(1));
            };
            // BSD inherits O_NONBLOCK from the listener. Wait for CONNECT.
            socket.set_nonblocking(false).unwrap();
            socket
                .set_read_timeout(Some(Duration::from_secs(2)))
                .unwrap();
            let mut bytes = [0; 512];
            let n = socket.read(&mut bytes).unwrap();
            assert!(bytes[..n].starts_with(b"CONNECT "));
            if status == 407 {
                socket
                    .write_all(b"HTTP/1.1 407 password\r\n\r\nINJECTED")
                    .unwrap();
            }
            if status == 1 {
                cancel.store(true, Ordering::Release);
            }
            let e = get.join().unwrap().unwrap_err().to_string();
            assert!(e.contains(expected), "{e}");
            assert!(!e.contains("password") && !e.contains("INJECTED"));
        });
    }
}

#[test]
fn proxy_suppresses_task_id_even_when_the_node_is_named_tasks() {
    let p = Mock::start(true, |_| Mock::reply("403 forbidden", ""));
    let mut c = p.config();
    c.insert("proxy", &p.url);
    c.insert("apiUrl", "https://pve2:8006");
    let api = ProxmoxApi::new(&c, &p.env()).unwrap();
    let e = api.wait_task("tasks", "UPID:INJECTED", None).unwrap_err();
    assert!(e.to_string().contains("/nodes/tasks/tasks/{upid}/status"));
    assert!(!format!("{e:?}").contains("INJECTED"));
}

#[test]
fn inspecting_proxy_agent_not_running_remains_a_wait() {
    let p = Mock::start(true, |_| {
        Mock::reply("500 agent is not running INJECTED", "")
    });
    let mut c = p.config();
    c.insert("proxy", &p.url);
    c.insert("apiUrl", "https://pve2:8006");
    let api = ProxmoxApi::new(&c, &p.env()).unwrap();
    assert!(
        api.interfaces(&api.guest(100).unwrap(), None)
            .unwrap()
            .is_none()
    );
}

#[test]
fn inspecting_proxy_ca_name_failure_withholds_certificate_and_sends_no_token() {
    let p = Mock::start(true, |_| Mock::ok("100"));
    let mut c = p.config();
    c.insert("apiUrl", "https://different-name:8006");
    c.insert("proxy", &p.url);
    c.insert("tls", object! {"caFile"=>"~/ca.pem"});
    let get = |c: &_| ProxmoxApi::new(c, &p.env()).unwrap().next_id(None, None);
    let e = get(&c).unwrap_err();
    assert!(e.to_string().contains("ALTNAME"));
    assert!(!format!("{e}{e:?}").contains("pve2"));
    c.insert("tls", object! {"caFile"=>"~/ca.pem","serverName"=>"pve2"});
    assert_eq!(get(&c).unwrap(), 100);
    assert_eq!(p.connects.lock().unwrap().len(), 2);
    assert_eq!(p.received().len(), 1);
}
