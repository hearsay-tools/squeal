use super::{LaneStart, OnSlowDisk};
use crate::provider::{ProviderTraits, Sharing};
use squeal_json::{Object, Value};
use squeal_keys::js::is_js_whitespace;

pub const PROVIDERS: &[ProviderTraits] = &[
    ProviderTraits {
        kind: "ssh",
        sharing: Sharing::Never,
        start: LaneStart::Eager,
        on_slow_disk: OnSlowDisk::Warn,
        replace_on_slow_disk: false,
        validate: ssh,
        template: |_| String::new(),
        template_from_state: |_| Default::default(),
    },
    ProviderTraits {
        kind: "command",
        sharing: Sharing::WhenSleepsOnIdle,
        start: LaneStart::Eager,
        on_slow_disk: OnSlowDisk::Warn,
        replace_on_slow_disk: true,
        validate: command,
        template: |c| digest(c.get("acquire").unwrap_or(&Value::Null)),
        template_from_state: |_| Default::default(),
    },
    ProviderTraits {
        kind: "agent37",
        sharing: Sharing::Always,
        start: LaneStart::OnDemand,
        on_slow_disk: OnSlowDisk::Refuse,
        replace_on_slow_disk: true,
        validate: agent37::validate,
        template: |c| agent37::template(c).to_string(),
        template_from_state: |v| v.as_object().map(agent37::template).unwrap_or_default(),
    },
    ProviderTraits {
        kind: "proxmox",
        sharing: Sharing::Always,
        start: LaneStart::OnDemand,
        on_slow_disk: OnSlowDisk::Warn,
        replace_on_slow_disk: false,
        validate: proxmox::validate,
        template: proxmox::template,
        template_from_state: |_| Default::default(),
    },
];
mod agent37;
mod proxmox;
mod url;

pub fn provider_of(kind: &str) -> Option<&'static ProviderTraits> {
    PROVIDERS.iter().find(|p| p.kind == kind)
}

fn digest(value: &Value) -> String {
    squeal_keys::digest::sha256_text(&squeal_json::to_string(value))
}

fn plain(s: &str) -> bool {
    !s.chars().any(char::is_control)
}

fn nonempty(s: &str) -> bool {
    !s.is_empty() && plain(s)
}

pub fn valid_target(s: &str) -> bool {
    nonempty(s) && !s.starts_with('-') && !s.contains(is_js_whitespace)
}

fn args(v: &Value, required: bool) -> bool {
    v.as_array().is_some_and(|a| {
        (!required || a.first().is_some_and(|v| v != &""))
            && a.iter().all(|v| v.as_str().is_some_and(plain))
    })
}

fn places(c: &Object, optional: bool) -> Result<(), String> {
    for key in ["node", "cache"] {
        if !(optional && c.get(key).is_none())
            && !c.get(key).and_then(Value::as_str).is_some_and(nonempty)
        {
            return Err(format!("\"{key}\" must be a non-empty string"));
        }
    }
    Ok(())
}

fn ssh(c: &Object) -> Result<(), String> {
    super::known(c, &["target", "args", "node", "cache"])?;
    if !c
        .get("target")
        .and_then(Value::as_str)
        .is_some_and(valid_target)
    {
        return Err(
            r#""target" must be an SSH destination such as "build-box" or "me@host""#.into(),
        );
    }
    if c.get("args").is_some_and(|v| !args(v, false)) {
        return Err("\"args\" must be an array of strings".into());
    }
    places(c, false)
}

fn command(c: &Object) -> Result<(), String> {
    super::known(
        c,
        &[
            "acquire",
            "wake",
            "sleep",
            "release",
            "timeoutMs",
            "node",
            "cache",
        ],
    )?;
    if !c.get("acquire").is_some_and(|v| args(v, true)) {
        return Err(
            r#""acquire" must be a non-empty argument list such as ["~/bin/lan-up"]"#.into(),
        );
    }
    for key in ["wake", "sleep", "release"] {
        if c.get(key).is_some_and(|v| !args(v, true)) {
            return Err(format!("\"{key}\" must be a non-empty argument list"));
        }
    }
    if c.get("timeoutMs")
        .is_some_and(|v| !super::number(v).is_some_and(|n| n > 0.))
    {
        return Err("\"timeoutMs\" must be a positive number".into());
    }
    places(c, false)
}

fn word(s: &str) -> bool {
    !s.is_empty()
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
}

fn user(s: &str) -> bool {
    word(s) && s.len() <= 64 && (s.starts_with('_') || s.as_bytes()[0].is_ascii_alphabetic())
}

fn env_name(s: &str) -> bool {
    s.as_bytes()
        .first()
        .is_some_and(|b| b.is_ascii_alphabetic() || *b == b'_')
        && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

fn given<'a>(c: &'a Object, key: &str) -> Option<&'a Value> {
    c.get(key).filter(|v| !v.is_null())
}

fn allowed(v: Option<&Value>, key: &str, choices: &[&str]) -> Result<(), String> {
    if v.is_some_and(|v| !v.as_str().is_some_and(|s| choices.contains(&s))) {
        return Err(format!(
            "\"{key}\" must be one of \"{}\"",
            choices.join("\", \"")
        ));
    }
    Ok(())
}

fn integer(v: Option<&Value>, key: &str, min: usize) -> Result<(), String> {
    if v.is_some_and(|v| super::whole(v).is_none_or(|n| n < min)) {
        return Err(if min == 1 {
            format!("\"{key}\" must be a positive integer")
        } else {
            format!("\"{key}\" must be an integer of at least {min}")
        });
    }
    Ok(())
}

fn proxy(c: &Object) -> Result<(), String> {
    let proxy = given(c, "proxy");
    let env = given(c, "proxyEnv");
    if proxy.is_some_and(|v| v.as_bool() != Some(false) && !v.as_str().is_some_and(url::proxy)) {
        return Err(r#""proxy" must be false, null or an http: or https: URL with no credential, such as "http://proxy.example:3128" (put a proxy credential in the variable "proxyEnv" names)"#.into());
    }
    if env.is_some_and(|v| !v.as_str().is_some_and(env_name)) {
        return Err(r#""proxyEnv" must name an environment variable, such as "SQUEAL_PROXY" (never the proxy URL itself)"#.into());
    }
    if proxy.is_some() && env.is_some() {
        return Err(r#""proxy" and "proxyEnv" cannot both be set: use one"#.into());
    }
    Ok(())
}
