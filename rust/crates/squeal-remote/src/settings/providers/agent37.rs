use super::{allowed, env_name, integer, nonempty, places, proxy, url, user, word};
use squeal_json::{JsString, Object, Value};

pub(super) fn template(c: &Object) -> JsString {
    let string = |k| c.get(k).and_then(Value::as_js_str);
    if let Some(name) = string("template").filter(|v| *v != "agent37-base") {
        return name.clone();
    }
    let mut name = string("region").cloned().unwrap_or_else(|| "eu".into());
    name.push_str("/");
    if let Some(kind) = string("type") {
        name.push_js(kind);
    } else {
        name.push_str("vm");
    }
    name
}

fn template_name(s: &str) -> bool {
    let (name, tag) = s.split_once('@').map_or((s, None), |(n, t)| (n, Some(t)));
    crate::pools::valid_name(name)
        && name.len() <= 128
        && tag.is_none_or(|t| word(t) && t.len() <= 64)
}

fn tunnel(s: &str) -> bool {
    s.contains("{id}")
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b".{}-".contains(&b))
}

pub(super) fn validate(c: &Object) -> Result<(), String> {
    super::super::known(
        c,
        &[
            "region",
            "type",
            "vcpu",
            "memoryGb",
            "diskGb",
            "autoSleepMinutes",
            "apiKeyEnv",
            "sshKeyPath",
            "bootstrap",
            "apiBaseUrl",
            "tunnelHostTemplate",
            "node",
            "cache",
            "template",
            "sshUser",
            "proxy",
            "proxyEnv",
        ],
    )?;
    allowed(c.get("region"), "region", &["eu", "us", "ap-south"])?;
    allowed(c.get("type"), "type", &["vm", "performance", "default"])?;
    allowed(
        c.get("bootstrap"),
        "bootstrap",
        &["git-bundle", "tree-sync"],
    )?;
    for key in ["vcpu", "memoryGb", "diskGb"] {
        integer(c.get(key), key, 1)?;
    }
    let region = c.get("region").and_then(Value::as_str).unwrap_or("eu");
    if c.get("type").is_some_and(|v| v == &"default") && region != "us" {
        return Err(format!(
            r#"Agent37 {region} does not support "default" (gVisor); use "vm" or "performance""#
        ));
    }
    if c.get("autoSleepMinutes")
        .is_some_and(|v| !super::super::whole(v).is_some_and(|n| (5..=1440).contains(&n)))
    {
        return Err("\"autoSleepMinutes\" must be a whole number of minutes from 5 to 1440".into());
    }
    let invalid =
        |key, check: fn(&str) -> bool| c.get(key).is_some_and(|v| !v.as_str().is_some_and(check));
    if invalid("apiKeyEnv", |s| {
        env_name(s) && !s.to_ascii_lowercase().starts_with("sk_")
    }) {
        return Err(r#""apiKeyEnv" must name an environment variable, such as "AGENT37_API_KEY" (never the key itself)"#.into());
    }
    if invalid("sshKeyPath", nonempty) {
        return Err("\"sshKeyPath\" must be a non-empty path".into());
    }
    if invalid("template", template_name) {
        return Err(r#""template" must be a template name, optionally pinned, such as "agent37-ubuntu" or "my-vm@2""#.into());
    }
    if invalid("sshUser", user) {
        return Err(r#""sshUser" must be a login name, such as "root" or "node""#.into());
    }
    if invalid("apiBaseUrl", url::api_base) {
        return Err("\"apiBaseUrl\" must be an http: or https: URL with no credential".into());
    }
    if invalid("tunnelHostTemplate", tunnel) {
        return Err(r#""tunnelHostTemplate" must be a host name with "{id}", such as "{id}-22022.agent37.app""#.into());
    }
    proxy(c)?;
    places(c, false)
}
