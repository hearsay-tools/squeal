use super::fixture::Fixture;
use squeal_hosts::container::Ready;
use squeal_json::to_string;
use squeal_keys::{
    digest::sha256_text,
    environment::{KEY_FORMAT_VERSION, RunnerEnvironment, environment_hash},
};

fn hash(ready: &Ready) -> String {
    let mut runner = RunnerEnvironment {
        resolved_config: "{\"x\":1}".into(),
        ..Default::default()
    };
    ready.key.apply(&mut runner);
    assert!(
        runner
            .resolved_config
            .starts_with("{\"x\":1,\"container\":{")
    );
    environment_hash(&ready.key.core, &runner, |_| None, KEY_FORMAT_VERSION).unwrap()
}

#[test]
fn native_identity_uses_the_container_machine_and_image_not_the_daemon() {
    let f = Fixture::new();
    f.allow(true);
    let mut r = f.runner();
    let first = r.preflight("tool").unwrap();
    let core = &first.key.core;
    assert_eq!(
        (
            &*core.node_version,
            &*core.arch,
            &*core.platform,
            &*core.installed_dependencies
        ),
        ("native", "x64", "linux", "container")
    );
    assert_eq!(
        to_string(&first.key.descriptor),
        r#"{"keyMode":"image-id","imageId":"sha256:abc","repoDigest":"repo@sha256:def","env":[["IMAGE","a"],["MODE","dev"]],"services":[]}"#
    );
    assert_eq!(hash(&first), hash(&r.preflight("tool").unwrap()));
    f.policy("demo", "other");
    assert_ne!(hash(&first), hash(&r.preflight("tool").unwrap()));
    f.policy("demo", "dev");
    f.write("rebuilt", "");
    let next = r.preflight("tool").unwrap();
    assert_eq!(next.key.core.arch, "arm64");
    assert_ne!(hash(&first), hash(&next));
}

#[test]
fn build_content_orders_packages_files_and_services_and_ignores_slot_and_image_env() {
    let f = Fixture::new();
    f.allow(true);
    let mut r = f.runner();
    let config = r#"{"containers":{"backend":{"image":"demo","workdir":"/app","dockerfileInputs":["gone","Dockerfile"],"dependencyServices":["db"],"env":{"SQUEAL_SLOT":"3","HOME":"/home","PYTHONPYCACHEPREFIX":"tmp","MODE":"dev"}}}}"#;
    f.write("squeal.config.json", config);
    f.write("Dockerfile", "test");
    let first = r.preflight("tool").unwrap();
    assert_eq!(
        to_string(&first.key.descriptor),
        format!(
            r#"{{"keyMode":"build-content","packages":{{"manager":"dpkg","hash":"{}"}},"dockerfileInputs":[["Dockerfile","{}"],["gone","missing"]],"env":[["MODE","dev"]],"services":[["db","postgres:16",["repo@sha256:def"]]]}}"#,
            sha256_text("a=1\nz=2"),
            sha256_text("test")
        )
    );
    f.write(
        "squeal.config.json",
        &config.replace("/app", "/work").replace("\"3\"", "\"5\""),
    );
    let moved = r.preflight("tool").unwrap();
    assert_ne!(first.launch_stamp, moved.launch_stamp);
    assert_eq!(hash(&first), hash(&moved));
    f.write("Dockerfile", "new");
    assert_ne!(hash(&first), hash(&r.preflight("tool").unwrap()));
    assert!(!f.read("calls").contains(" node "));
}

#[test]
fn only_an_exact_js_handshake_can_change_the_runtime_identity() {
    let f = Fixture::new();
    f.allow(true);
    let key = f.runner().preflight("tool").unwrap().key;
    let mut started = squeal_wire::HostStarted::try_from(
        &squeal_json::parse(
            r#"{
        "version":"1.0.0","protocol":1,
        "host":{"pid":1,"nodeVersion":"v22.19.0","platform":"linux","arch":"arm64"},
        "adapter":{"name":"vitest","adapterVersion":"1","focuses":false,"members":[]},
        "values":{"omittedTestFiles":0,"widths":{}}
    }"#,
        )
        .unwrap(),
    )
    .unwrap();
    assert!(key.for_js_host(&started, "2.0.0").is_err());
    let js = key.for_js_host(&started, "1.0.0").unwrap();
    assert_eq!(js.core.node_version, "v22.19.0");
    assert_eq!(js.core.arch, "arm64");
    assert_eq!(key.core.node_version, "native");
    started.host.node_version = "v22.18.9".into();
    assert!(key.for_js_host(&started, "1.0.0").is_err());
}
