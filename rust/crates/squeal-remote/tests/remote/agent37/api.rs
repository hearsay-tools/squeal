use super::{
    config, env,
    servers::{Tls, answer, api, connect, head, serve},
};
use squeal_remote::providers::agent37::{Agent37Api, Agent37Error};
use std::io::{Read, Write};
const UP: &str = r#"{"id":"abc","status":"running","mount_path":"/root","template":"test@2"}"#;
#[test]
fn direct_trust_no_proxy_and_untrusted_certificate() {
    let dir = tempfile::tempdir().unwrap();
    let ca = dir.path().join("ca");
    let tls = Tls::new(&ca);
    let server = tls.clone();
    let (port, job) = serve(move |s| answer(&mut server.wrap(s), 200, UP));
    let e = env(
        dir.path(),
        &[
            ("AGENT37_API_KEY", "private"),
            ("HTTPS_PROXY", "127.0.0.1:9"),
            ("NO_PROXY", "localhost"),
            ("NODE_EXTRA_CA_CERTS", ca.to_str().unwrap()),
        ],
    );
    let c = config(&format!("https://localhost:{port}"));
    let found = Agent37Api::new(&c, &e)
        .unwrap()
        .inspect("abc", None)
        .unwrap()
        .unwrap();
    assert_eq!(found.template.as_deref(), Some("test@2"));
    assert_eq!(found.mount_path.as_deref(), Some("/root"));
    let req = job.join().unwrap();
    assert!(req.contains("Authorization: Bearer private\r\n"));
    let (port, job) = serve(move |s| tls.wrap(s).read(&mut [0]).is_err());
    let e = env(dir.path(), &[("AGENT37_API_KEY", "private")]);
    let c = config(&format!("https://127.0.0.1:{port}"));
    assert!(
        Agent37Api::new(&c, &e)
            .unwrap()
            .inspect("abc", None)
            .unwrap_err()
            .to_string()
            .contains("certificate")
    );
    assert!(job.join().unwrap());
}
#[test]
fn proxy_choices_use_connect_with_injection_and_isolate_basic_credentials() {
    let dir = tempfile::tempdir().unwrap();
    let ca = dir.path().join("ca");
    for mode in ["env", "explicit", "variable"] {
        let tls = Tls::new(&ca);
        let (port, job) = serve(move |s| {
            let mut outer: Box<dyn Duplex> = if mode == "variable" {
                Box::new(tls.wrap(s))
            } else {
                Box::new(s)
            };
            let proxy = connect(&mut outer);
            let req = answer(&mut tls.wrap(outer), 404, "");
            (proxy, req)
        });
        let proxy = format!("http://127.0.0.1:{port}");
        let secure = format!("https://u:p@localhost:{port}");
        let mut c = config("https://localhost");
        if mode == "variable" {
            c.insert("proxyEnv", "ROUTE");
        } else if mode == "explicit" {
            c.insert("proxy", &proxy);
        }
        let e = env(
            dir.path(),
            &[
                ("NODE_EXTRA_CA_CERTS", ca.to_str().unwrap()),
                ("HTTPS_PROXY", &proxy),
                ("ROUTE", &secure),
                ("NO_PROXY", if mode == "env" { "" } else { "*" }),
            ],
        );
        assert!(
            Agent37Api::new(&c, &e)
                .unwrap()
                .inspect("abc", None)
                .unwrap()
                .is_none()
        );
        let (proxy, req) = job.join().unwrap();
        assert!(proxy.starts_with("CONNECT localhost:443 "));
        assert_eq!(
            proxy.contains("Proxy-Authorization: Basic dTpw"),
            mode == "variable"
        );
        assert!(!proxy.contains("Bearer"));
        assert!(req.contains("Authorization: Bearer placeholder"));
        assert!(!req.contains("Basic"));
    }
}
trait Duplex: Read + Write {}
impl<T: Read + Write> Duplex for T {}
#[test]
fn rejects_unset_routes_missing_keys_and_reflected_proxy_text() {
    let dir = tempfile::tempdir().unwrap();
    let mut c = config("https://localhost:9");
    let (port, job) = serve(|mut s| {
        let h = head(&mut s);
        s.write_all(b"HTTP/1.1 407 private\r\nX-Echo: injected\r\n\r\n")
            .unwrap();
        h
    });
    let proxy = format!("http://user:password@127.0.0.1:{port}");
    let e = env(dir.path(), &[("HTTPS_PROXY", &proxy)]);
    let fail = |c: &squeal_json::Object| {
        Agent37Api::new(c, &e)
            .unwrap()
            .inspect("abc", None)
            .unwrap_err()
            .to_string()
    };
    let mut missing = c.clone();
    missing.insert("proxyEnv", "UNSET");
    assert!(fail(&missing).contains("UNSET"));
    assert_eq!(
        fail(&c),
        format!("proxy 127.0.0.1:{port} refused CONNECT localhost:9: 407")
    );
    job.join().unwrap();
    c.insert("proxy", false);
    assert!(fail(&c).contains("no Agent37 API key"));
}
#[test]
fn retry_only_try_again_and_discard_peer_text() {
    let busy = (409, r#"{"error":{"code":"try_again","message":"private"}}"#);
    let (url, job) = api(vec![
        busy,
        (200, UP),
        busy,
        busy,
        (401, r#"{"error":{"code":"Bearer injected"}}"#),
        (403, r#"{"error":{"code":"forbidden","message":"private"}}"#),
        (200, "bad"),
        (404, ""),
    ]);
    let dir = tempfile::tempdir().unwrap();
    let e = env(dir.path(), &[("AGENT37_API_KEY", "private")]);
    let mut a = Agent37Api::new(&config(&url), &e).unwrap();
    a.retry_ms = 1;
    a.retries = 1;
    assert_eq!(a.start("abc", None).unwrap().status, "running");
    let err = a.start("abc", None).unwrap_err();
    let typed = err.downcast_ref::<Agent37Error>().unwrap();
    assert_eq!(typed.status, 409);
    assert_eq!(typed.code, Some("try_again"));
    assert_eq!(
        err.to_string(),
        "Agent37 POST /v1/instances/abc/start answered 409 (try_again)"
    );
    let err = a.inspect("abc", None).unwrap_err();
    assert_eq!(
        err.to_string(),
        "Agent37 GET /v1/instances/abc answered 401"
    );
    assert!(!format!("{err:?}").contains("injected"));
    assert_eq!(
        a.sleep("abc").unwrap_err().to_string(),
        "Agent37 POST /v1/instances/abc/sleep answered 403 (forbidden)"
    );
    assert!(
        a.inspect("abc", None)
            .unwrap_err()
            .to_string()
            .contains("no instance")
    );
    assert!(!a.remove("abc", None).unwrap());
    assert_eq!(job.join().unwrap().len(), 8);
}
#[test]
fn api_uses_only_origin_and_path_even_for_empty_username_url() {
    let dir = tempfile::tempdir().unwrap();
    let (port, job) = serve(|mut s| {
        answer(
            &mut s,
            200,
            r#"{"id":"abc","status":"starting","template":1,"mount_path":null}"#,
        )
    });
    let c = config(&format!(
        "http://:ignored@127.0.0.1:{port}/root/?ignored#ignored"
    ));
    let e = env(dir.path(), &[("AGENT37_API_KEY", "private")]);
    let found = Agent37Api::new(&c, &e)
        .unwrap()
        .inspect("abc", None)
        .unwrap()
        .unwrap();
    assert!(found.template.is_none() && found.mount_path.is_none());
    let msg = job.join().unwrap();
    assert!(msg.starts_with("GET /root/v1/instances/abc HTTP/1.1"));
    assert!(!msg.contains("ignored"));
}
