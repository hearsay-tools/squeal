use super::{
    allowed, digest, env_name, given, integer, nonempty, places, proxy, url, user, valid_target,
    word,
};
use crate::pools::valid_name;
use squeal_json::object;
use squeal_json::{Object, Value};
use squeal_keys::js::is_js_whitespace;

pub(super) fn template(c: &Object) -> String {
    let get = |k| given(c, k).cloned().unwrap_or(Value::Null);
    let text = |k| given(c, k).and_then(Value::as_str);
    let guest = text("guestType").unwrap_or("qemu");
    digest(&object! {
        "apiUrl" => text("apiUrl").unwrap_or_default().trim_end_matches('/'),
        "pveNode" => get("pveNode"), "guestType" => guest, "template" => get("template"),
        "pool" => get("pool"), "clone" => text("clone").unwrap_or("linked"),
        "storage" => get("storage"), "cores" => get("cores"), "memoryMb" => get("memoryMb"),
        "diskGb" => get("diskGb"), "cpu" => get("cpu"),
        "sshUser" => text("sshUser").unwrap_or(if guest == "lxc" {"root"} else {"ubuntu"}),
        "bootstrap" => text("bootstrap").unwrap_or("git-bundle")
    })
}

fn token(s: &str) -> bool {
    let Some((id, name)) = s.split_once('!') else {
        return false;
    };
    id.split_once('@').is_some_and(|(u, r)| word(u) && word(r))
        && word(name)
        && name.as_bytes()[0].is_ascii_alphabetic()
}

fn cidr(s: &str) -> bool {
    let Some((ip, length)) = s.split_once('/') else {
        return false;
    };
    let fits = |s: &str, digits, max| {
        s.len() <= digits
            && s.bytes().all(|b| b.is_ascii_digit())
            && s.parse::<u16>().is_ok_and(|n| n <= max)
    };
    fits(length, 2, 32) && ip.split('.').count() == 4 && ip.split('.').all(|s| fits(s, 3, 255))
}

fn fingerprint(s: &str) -> bool {
    let hex = |s: &str| s.bytes().all(|b| b.is_ascii_hexdigit());
    (s.len() == 64 && hex(s)) || (s.len() == 95 && s.split(':').all(|p| p.len() == 2 && hex(p)))
}

fn host(s: &str) -> bool {
    valid_name(s) && !s.contains('_') && s.as_bytes().last().is_some_and(u8::is_ascii_alphanumeric)
}

fn tls(v: &Value) -> Result<(), String> {
    let forms = r#""tls" must be one of { "caFile", "serverName"? }, { "fingerprint" } or { "insecure": true }"#;
    let t = v.as_object().ok_or(forms)?;
    let mut keys: Vec<_> = t.iter().map(|(k, _)| k.as_str().unwrap_or("")).collect();
    keys.sort();
    match keys.as_slice() {
        ["caFile"] | ["caFile", "serverName"] => {
            if !v["caFile"].as_str().is_some_and(nonempty) {
                return Err("\"tls.caFile\" must be a non-empty path".into());
            }
            if t.get("serverName")
                .is_some_and(|v| !v.as_str().is_some_and(host))
            {
                return Err(r#""tls.serverName" must be a host name, such as "pve2""#.into());
            }
        }
        ["fingerprint"] => {
            if !v["fingerprint"].as_str().is_some_and(fingerprint) {
                return Err("\"tls.fingerprint\" must be a SHA-256 fingerprint: 64 hex digits, colons allowed".into());
            }
        }
        ["insecure"] => {
            if v["insecure"].as_bool() != Some(true) {
                return Err("\"tls.insecure\" must be true".into());
            }
        }
        _ => return Err(forms.into()),
    }
    Ok(())
}

pub(super) fn validate(c: &Object) -> Result<(), String> {
    super::super::known(
        c,
        &[
            "apiUrl",
            "pveNode",
            "tokenId",
            "tokenSecretEnv",
            "proxy",
            "proxyEnv",
            "tls",
            "guestType",
            "template",
            "pool",
            "clone",
            "storage",
            "cores",
            "memoryMb",
            "diskGb",
            "cpu",
            "sshUser",
            "sshKeyPath",
            "sshPublicKeyPath",
            "sshJumpHost",
            "ipFilter",
            "sleep",
            "bootstrap",
            "node",
            "cache",
        ],
    )?;
    let get = |k| given(c, k);
    let valid = |k, check: fn(&str) -> bool| get(k).and_then(Value::as_str).is_some_and(check);
    let invalid = |k, check: fn(&str) -> bool| get(k).is_some() && !valid(k, check);
    if !valid("apiUrl", url::secure) {
        return Err(r#""apiUrl" must be an https: URL with no credential, query or fragment, such as "https://pve.example:8006""#.into());
    }
    if !valid("pveNode", valid_name) {
        return Err(r#""pveNode" must be the Proxmox VE node name, such as "pve2""#.into());
    }
    let token_msg = r#""tokenId" must be an API token id, such as "squeal@pve!runner""#;
    if get("tokenId").is_none() && get("proxy").and_then(Value::as_bool) == Some(false) {
        return Err(format!(
            r#"{token_msg}; it is required with "proxy": false, since no proxy can add it"#
        ));
    }
    if invalid("tokenId", token) {
        return Err(token_msg.into());
    }
    if invalid("tokenSecretEnv", env_name) {
        return Err(r#""tokenSecretEnv" must name an environment variable, such as "PROXMOX_TOKEN_SECRET" (never the secret itself)"#.into());
    }
    proxy(c)?;
    if let Some(v) = get("tls") {
        tls(v)?;
    }
    allowed(get("guestType"), "guestType", &["qemu", "lxc"])?;
    let lxc = get("guestType").is_some_and(|v| v == &"lxc");
    if !valid("template", valid_name)
        && get("template")
            .and_then(super::super::whole)
            .is_none_or(|n| n < 100)
    {
        return Err("\"template\" must be a template VMID (100 or more) or a template name".into());
    }
    if !valid("pool", valid_name) {
        return Err(
            r#""pool" must be the Proxmox VE pool the token is scoped to, such as "squeal""#.into(),
        );
    }
    allowed(get("clone"), "clone", &["linked", "full"])?;
    if invalid("storage", valid_name) {
        return Err(r#""storage" must be a storage name, such as "local-lvm""#.into());
    }
    if get("storage").is_some() && !get("clone").is_some_and(|v| v == &"full") {
        return Err(r#""storage" applies to "clone": "full" only; a linked clone stays on its template's storage"#.into());
    }
    for (key, n) in [("cores", 1), ("memoryMb", 512), ("diskGb", 1)] {
        integer(get(key), key, n)?;
    }
    if invalid("cpu", |s| nonempty(s) && !s.contains(is_js_whitespace)) {
        return Err(r#""cpu" must be a CPU model, such as "host""#.into());
    }
    if lxc && get("cpu").is_some() {
        return Err(
            r#""cpu" applies to "guestType": "qemu" only; a container uses the host's CPU"#.into(),
        );
    }
    if invalid("sshUser", user) {
        return Err(r#""sshUser" must be a login name, such as "ubuntu""#.into());
    }
    for key in ["sshKeyPath", "sshPublicKeyPath"] {
        if invalid(key, nonempty) {
            return Err(format!("\"{key}\" must be a non-empty path"));
        }
    }
    if lxc && get("sshPublicKeyPath").is_some() {
        return Err(r#""sshPublicKeyPath" applies to "guestType": "qemu" only; the Proxmox VE API cannot put SSH keys into an LXC clone, so bake the public key into the LXC template"#.into());
    }
    if invalid("sshJumpHost", valid_target) {
        return Err(r#""sshJumpHost" must be an SSH destination, such as "user@bastion""#.into());
    }
    if invalid("ipFilter", cidr) {
        return Err(r#""ipFilter" must be an IPv4 CIDR, such as "192.168.1.0/24""#.into());
    }
    if lxc {
        allowed(get("sleep"), "sleep", &["stop", "shutdown"]).map_err(|s| {
            format!(
                r#"{s} on "guestType": "lxc" (a container cannot hibernate or pause on Proxmox VE)"#
            )
        })?;
    } else {
        allowed(
            get("sleep"),
            "sleep",
            &["hibernate", "pause", "stop", "shutdown"],
        )?;
    }
    allowed(get("bootstrap"), "bootstrap", &["git-bundle", "tree-sync"])?;
    places(c, true)
}
