//! The action and status poll share one closed reply, pinned to the original action and id.
use squeal_json::Value;

fn string(v: &Value) -> bool {
    v.as_str().is_some_and(|s| !s.is_empty())
}
fn size(v: &Value, n: usize) -> bool {
    v.as_object().is_some_and(|o| o.len() == n)
}
pub(crate) fn valid(v: &Value) -> bool {
    let Some(op) = v["type"].as_str() else {
        return false;
    };
    let poll = op.strip_suffix("-status");
    let token = match poll.unwrap_or(op) {
        "exec-begin" | "exec-end" => true,
        "remote-sleep" | "remote-reach-now" | "exec-reconcile" => false,
        _ => return false,
    };
    if poll.is_some() {
        size(v, 2) && string(&v["requestId"])
    } else if token {
        size(v, 2) && string(&v["token"])
    } else {
        size(v, 1)
    }
}

pub(super) fn matches(request: &Value, v: &Value) -> bool {
    let Some(op) = request["type"].as_str() else {
        return false;
    };
    let action = op.strip_suffix("-status").unwrap_or(op);
    if !size(v, 7)
        || v["schemaVersion"] != 1
        || v["ok"].as_bool() != Some(true)
        || v["type"] != action
        || !string(&v["requestId"])
        || (action != op && request["requestId"] != v["requestId"])
    {
        return false;
    }
    let (Some(out), Some(err)) = (v.get("outcome"), v.get("error")) else {
        return false;
    };
    match v["settled"].as_bool() {
        Some(false) => out.is_null() && err.is_null(),
        Some(true) if out.is_null() => err.as_str().is_some(),
        Some(true) => err.is_null() && outcome(action, out),
        None => false,
    }
}
fn outcome(action: &str, v: &Value) -> bool {
    let reason = || size(v, 2) && v["reason"].as_str().is_some();
    if action == "exec-begin" {
        return match v["placement"].as_str() {
            Some("local" | "refused") => reason(),
            Some("remote") => {
                let ssh = &v["ssh"];
                size(v, 8)
                    && [
                        "machineId",
                        "treeRoot",
                        "envPath",
                        "nodeVersion",
                        "platform",
                    ]
                    .iter()
                    .all(|&key| v[key].as_str().is_some())
                    && v.get("pool")
                        .is_some_and(|p| p.is_null() || p.as_str().is_some())
                    && string(&ssh["destination"])
                    && ssh["args"]
                        .as_array()
                        .is_some_and(|a| a.iter().all(|s| s.as_str().is_some()))
                    && (size(ssh, 2) || size(ssh, 3) && string(&ssh["ssh"]))
            }
            _ => false,
        };
    }
    match (action, v["kind"].as_str()) {
        ("exec-end" | "remote-sleep", Some("none")) => reason(),
        ("exec-end", Some("swept")) => size(v, 2) && v["deleted"].as_i64().is_some_and(|n| n >= 0),
        ("exec-end", Some("sweep-failed")) => size(v, 2) && v["error"].as_str().is_some(),
        ("remote-sleep", Some(k @ ("busy" | "slept" | "always-on"))) => {
            string(&v["provider"])
                && string(&v["machine"])
                && if k == "busy" {
                    size(v, 4) && string(&v["reason"])
                } else {
                    size(v, 3)
                }
        }
        ("remote-reach-now" | "exec-reconcile", Some("done")) => size(v, 1),
        _ => false,
    }
}
#[test]
fn action_status_is_closed_and_bound_to_its_family() {
    use squeal_json::object;
    let request = object! {"type"=>"exec-end-status","requestId"=>"a"};
    let reply = |id: &str, v: Value| object! {"schemaVersion"=>1,"ok"=>true,"type"=>"exec-end","requestId"=>id,"settled"=>true,"error"=>Value::Null,"outcome"=>v};
    let swept = object! {"kind"=>"swept","deleted"=>0};
    assert!(matches(&request, &reply("a", swept.clone())));
    assert!(!matches(&request, &reply("b", swept)));
    assert!(!matches(
        &request,
        &reply("a", object! {"kind"=>"swept","deleted"=>0,"extra"=>1})
    ));
    assert!(!matches(
        &request,
        &reply("a", object! {"placement"=>"local","reason"=>"here"})
    ));
}
