use super::mock::Mock;
use squeal_remote::providers::proxmox::{
    ProxmoxApi, ProxmoxTaskError, ProxmoxTiming, is_retryable_race,
};
use std::sync::atomic::AtomicBool;

#[test]
fn task_proxy_withholds_id_status_and_log_including_errors() {
    let p = Mock::start(true, |r| {
        if r.contains("/log?") {
            Mock::ok(r#"[{"t":"INJECTED can't lock file"}]"#)
        } else if r.contains("bad") {
            Mock::reply("403 INJECTED", "")
        } else {
            Mock::ok(r#"{"status":"stopped","exitstatus":"INJECTED"}"#)
        }
    });
    let mut c = p.config();
    c.insert("apiUrl", "https://pve2");
    c.insert("proxy", &p.url);
    let api = ProxmoxApi::new(&c, &p.env()).unwrap();
    let e = api.wait_task("pve2", "UPID:INJECTED:/?", None).unwrap_err();
    assert!(is_retryable_race(e.as_ref()));
    assert_eq!(
        e.to_string(),
        "Proxmox task {upid} failed: can't lock file\nProxmox's text is withheld on proxied calls"
    );
    assert!(!format!("{e:?}").contains("INJECTED"));
    let e = api
        .wait_task("pve2", "UPID:bad:INJECTED", None)
        .unwrap_err();
    assert!(e.to_string().contains("/tasks/{upid}/status"));
    assert!(!format!("{e:?}").contains("INJECTED"));
}

#[test]
fn poll_until_stopped_and_cancel_even_when_task_already_finished() {
    let mut first = true;
    let p = Mock::new(move |r| {
        if r.starts_with("DELETE") {
            return Mock::reply("400 already gone", "");
        }
        if std::mem::take(&mut first) {
            return Mock::ok(r#"{"status":"running"}"#);
        }
        Mock::ok(r#"{"status":"stopped","exitstatus":"OK"}"#)
    });
    let api = ProxmoxApi::with_timing(
        &p.config(),
        &p.env(),
        ProxmoxTiming {
            task_poll_ms: (1, 2),
            ..Default::default()
        },
    )
    .unwrap();
    api.wait_task("pve2", "UPID:a!", None).unwrap();
    assert_eq!(
        api.stop_task("pve2", "UPID:a!").unwrap()["exitstatus"],
        "OK"
    );
    assert!(
        api.wait_task("pve2", "UPID:a!", Some(&AtomicBool::new(true)))
            .is_err()
    );
    assert_eq!(p.received().len(), 4);
    assert!(p.received()[2].starts_with("DELETE /api2/json/nodes/pve2/tasks/UPID%3Aa! "));
}

#[test]
fn warnings_fail_and_log_tail_reaches_past_ten_thousand_with_or_without_total() {
    for total in [true, false] {
        let p = Mock::new(move |r| {
            if r.contains("/status ") {
                return Mock::ok(r#"{"status":"stopped","exitstatus":"WARNINGS FAKEsecret"}"#);
            }
            let start: usize = r
                .split_once("?start=")
                .unwrap()
                .1
                .split('&')
                .next()
                .unwrap()
                .parse()
                .unwrap();
            let rows = (start..(start + 500).min(10011))
                .map(|n| format!(r#"{{"t":"line{n}"}}"#))
                .collect::<Vec<_>>()
                .join(",");
            let count = if total { r#", "total":10011"# } else { "" };
            Mock::reply("200 OK", &format!(r#"{{"data":[{rows}]{count}}}"#))
        });
        let api = ProxmoxApi::new(&p.config(), &p.env()).unwrap();
        let e = api.wait_task("pve2", "UPID:FAKEsecret", None).unwrap_err();
        let task = e.downcast_ref::<ProxmoxTaskError>().unwrap();
        assert_eq!(task.exitstatus, "WARNINGS [redacted]");
        assert_eq!(task.log_tail.len(), 20);
        assert_eq!(task.log_tail[19], "line10010");
        assert_eq!(p.received().len(), if total { 3 } else { 22 });
        assert!(!format!("{e:?}").contains("FAKEsecret"));
    }
}

#[test]
fn free_vmid_probe_skips_only_400_and_resolves_unambiguous_template() {
    let p = Mock::new(|r| {
        if r.contains("/qemu ") {
            return Mock::ok(
                r#"[{"template":"1","name":"tpl","vmid":900},{"name":"tpl","vmid":101}]"#,
            );
        }
        if r.contains("?vmid=101") {
            return Mock::reply("400 used", "");
        }
        if r.contains("?vmid=102") {
            return Mock::ok("102");
        }
        Mock::ok("100")
    });
    let mut c = p.config();
    c.insert("template", "tpl");
    let api = ProxmoxApi::new(&c, &p.env()).unwrap();
    assert_eq!(api.resolve_template(None).unwrap(), 900);
    assert_eq!(api.next_id(Some(100), None).unwrap(), 102);
}

#[test]
fn missing_guest_requires_matching_pool_evidence() {
    for (status, present) in [
        (403, false),
        (404, false),
        (500, false),
        (403, true),
        (401, false),
    ] {
        let p = Mock::new(move |r| {
            if r.contains("/pools/") {
                return Mock::ok(if present {
                    r#"{"members":[{"type":"qemu","vmid":"100"}]}"#
                } else {
                    r#"{"members":[{"type":"lxc","vmid":100}]}"#
                });
            }
            Mock::reply(&format!("{status} refused"), "")
        });
        let api = ProxmoxApi::new(&p.config(), &p.env()).unwrap();
        let state = api.guest(100).unwrap();
        let result = api.inspect_status(&state, None);
        if present || status == 401 {
            assert!(result.is_err())
        } else {
            assert_eq!(result.unwrap(), None)
        }
        assert_eq!(p.received().len(), if status == 401 { 1 } else { 2 });
    }
}

#[test]
fn stopped_task_with_no_log_budget_marks_truncation() {
    let p = Mock::new(|_| Mock::ok(r#"{"status":"stopped","exitstatus":"failed"}"#));
    let api = ProxmoxApi::with_timing(
        &p.config(),
        &p.env(),
        ProxmoxTiming {
            log_budget_ms: 0,
            ..Default::default()
        },
    )
    .unwrap();
    assert!(
        api.wait_task("pve2", "UPID:t", None)
            .unwrap_err()
            .to_string()
            .contains("[task log truncated before end]")
    );
}

#[test]
fn empty_configuration_task_is_distinct_from_malformed_envelope() {
    let p = Mock::new(|r| {
        if r.contains("/resize ") {
            Mock::reply("200 OK", "{}")
        } else {
            Mock::ok("null")
        }
    });
    let api = ProxmoxApi::new(&p.config(), &p.env()).unwrap();
    let guest = api.guest(100).unwrap();
    assert!(api.configure(&guest, None).unwrap().is_none());
    assert!(
        api.resize_disk(&guest, "scsi0", "20G")
            .unwrap_err()
            .to_string()
            .contains("answered no task id")
    );
    assert!(
        api.power(&guest, "start", squeal_json::Value::Null)
            .is_err()
    );
}

#[test]
fn a_short_final_log_slice_does_not_inherit_stale_retry_classes() {
    let p = Mock::new(|r| {
        if r.contains("/status ") {
            Mock::ok(r#"{"status":"stopped","exitstatus":"failed"}"#)
        } else if r.contains("start=0&") {
            Mock::reply("200 OK", r#"{"data":[{"t":"is locked"}],"total":800}"#)
        } else {
            assert!(r.contains("start=780&"));
            Mock::ok(r#"[{"t":"permission denied"}]"#)
        }
    });
    let api = ProxmoxApi::new(&p.config(), &p.env()).unwrap();
    let e = api.wait_task("pve2", "UPID:t", None).unwrap_err();
    assert!(!is_retryable_race(e.as_ref()));
    assert_eq!(
        e.downcast_ref::<ProxmoxTaskError>().unwrap().log_tail,
        ["permission denied"]
    );
}

#[test]
fn template_name_must_identify_exactly_one_template() {
    let p = Mock::new(|_| {
        Mock::ok(
            r#"[{"template":1,"name":"tpl","vmid":900},{"template":1,"name":"tpl","vmid":901}]"#,
        )
    });
    for (name, reason) in [("tpl", "2 qemu templates"), ("other", "no qemu template")] {
        let mut c = p.config();
        c.insert("template", name);
        let api = ProxmoxApi::new(&c, &p.env()).unwrap();
        assert!(
            api.resolve_template(None)
                .unwrap_err()
                .to_string()
                .contains(reason)
        );
    }
}
