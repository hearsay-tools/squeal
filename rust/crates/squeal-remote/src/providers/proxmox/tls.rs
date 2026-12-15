use super::{
    ProxmoxSettings, ProxmoxTiming,
    peer_text::{ProxmoxError, TASK, classify},
};
use crate::{
    provider::MachineResult,
    providers::{
        config::{env_value, owned_env},
        http::{self, Request, Trust},
        proxy::{LocalError, proxy_name, resolve_proxy, safe_reason},
    },
};
use squeal_json::{Object, Value, parse, to_string};
use squeal_worktree::WorktreeEnv;
use std::{
    sync::{OnceLock, atomic::AtomicBool},
    time::Duration,
};
use url::Url;

pub(super) fn encode(s: &str) -> String {
    use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};
    const SET: &percent_encoding::AsciiSet = &NON_ALPHANUMERIC
        .remove(b'-')
        .remove(b'_')
        .remove(b'.')
        .remove(b'!')
        .remove(b'~')
        .remove(b'*')
        .remove(b'\'')
        .remove(b'(')
        .remove(b')');
    utf8_percent_encode(s, SET).to_string()
}
fn form_of(form: &Value) -> String {
    form.as_object()
        .into_iter()
        .flat_map(Object::iter)
        .filter(|(_, v)| !v.is_null())
        .map(|(k, v)| {
            let text = match v {
                Value::Bool(b) => u8::from(*b).to_string(),
                Value::String(s) => s.to_string_lossy().into_owned(),
                _ => to_string(v),
            };
            format!("{}={}", encode(&k.to_string_lossy()), encode(&text))
        })
        .collect::<Vec<_>>()
        .join("&")
}
fn reason_of(mut reason: String, data: &Value) -> String {
    let message = data["message"].as_str().unwrap_or("").trim();
    if !message.is_empty() && message != reason {
        if !reason.is_empty() {
            reason.push_str("; ")
        }
        reason.push_str(message);
    }
    if data["errors"].as_object().is_some() {
        reason.push(' ');
        reason.push_str(&to_string(&data["errors"]));
    }
    reason
}

/// One worktree registration, no ambient credentials. A reattached machine
/// doesn't read files or open a network connection until its first action.
pub struct ProxmoxApi {
    pub(super) settings: ProxmoxSettings,
    pub(super) env: WorktreeEnv,
    pub(super) timing: ProxmoxTiming,
    trust: OnceLock<Trust>,
    host: String,
    port: u16,
    base: String,
}
impl ProxmoxApi {
    pub fn new(c: &Object, env: &WorktreeEnv) -> MachineResult<Self> {
        Self::with_timing(c, env, ProxmoxTiming::default())
    }
    pub fn with_timing(
        c: &Object,
        env: &WorktreeEnv,
        timing: ProxmoxTiming,
    ) -> MachineResult<Self> {
        let settings = ProxmoxSettings::new(c, env)?;
        let url = Url::parse(&settings.api_url)?;
        let host = url
            .host_str()
            .ok_or("invalid Proxmox host")?
            .trim_matches(['[', ']'])
            .into();
        Ok(Self {
            host,
            port: url.port().unwrap_or(443),
            base: format!("{}/api2/json", url.path().trim_end_matches('/')),
            trust: OnceLock::new(),
            env: owned_env(env),
            settings,
            timing,
        })
    }
    pub(super) fn trust(&self) -> MachineResult<&Trust> {
        if self.trust.get().is_none() {
            let _ = self.trust.set(self.settings.load_trust(&self.env)?);
        }
        Ok(self.trust.get().unwrap())
    }
    fn proxy(&self) -> Result<Option<Url>, LocalError> {
        resolve_proxy(&self.host, self.port, &self.settings.proxy, &self.env)
    }
    fn secret(&self) -> Option<&str> {
        env_value(&self.env, &self.settings.token_secret_env)
    }
    pub(super) fn redact(&self, s: &str) -> String {
        let mut out = s.to_owned();
        if let Some(secret) = self.secret() {
            for token in [
                secret.to_owned(),
                encode(secret),
                squeal_json::quote(secret).trim_matches('"').into(),
            ] {
                if !token.is_empty() {
                    out = out.replace(&token, "[redacted]");
                }
            }
        }
        out
    }
    fn authorization(&self, proxied: bool) -> MachineResult<String> {
        let id=self.settings.token_id.as_deref().or(proxied.then_some("proxy@pve!placeholder")).ok_or("Proxmox API token: \"tokenId\" is not set; set it, or reach the API through a proxy that adds the token")?;
        let secret=self.secret().or(proxied.then_some("placeholder")).ok_or_else(||format!("Proxmox API token secret: environment variable \"{}\" is not set; set it, or reach the API through a proxy that supplies it",self.settings.token_secret_env))?;
        Ok(format!("PVEAPIToken={id}={secret}"))
    }
    fn shown_path(&self, path: &str, proxied: bool) -> String {
        if proxied && let Some((head, rest)) = path.split_once("/tasks/") {
            let tail = rest.find('/').map_or("", |n| &rest[n..]);
            return format!("{head}/tasks/{TASK}{tail}");
        }
        self.redact(path)
    }
    pub(super) fn envelope(
        &self,
        method: &str,
        path: &str,
        form: Value,
        cancel: Option<&AtomicBool>,
    ) -> MachineResult<Value> {
        let trust = self.trust()?;
        let proxy = self.proxy()?;
        let proxied = proxy.is_some();
        let authorization = self.authorization(proxied)?;
        let write = matches!(method, "POST" | "PUT");
        let encoded = form_of(&form);
        let mut url = format!("{}{path}", self.base);
        if !write && !encoded.is_empty() {
            url.push('?');
            url.push_str(&encoded);
        }
        let mut request = Request::new(&self.host, self.port, method, &url);
        request.headers = vec![
            ("Authorization", &authorization),
            ("Accept", "application/json"),
        ];
        if write {
            request
                .headers
                .push(("Content-Type", "application/x-www-form-urlencoded"));
            request.body = Some(encoded.as_bytes());
        }
        let answer = match http::exchange(
            request,
            Some(trust),
            proxy.as_ref(),
            &self.env,
            Duration::from_millis(self.timing.call_ms),
            cancel,
        ) {
            Ok(v) => v,
            Err(e @ LocalError::FingerprintMismatch { .. }) => return Err(e.into()),
            Err(e) => {
                return Err(format!(
                    "Proxmox {method} {}: {}",
                    self.shown_path(path, proxied),
                    self.redact(&safe_reason(&e))
                )
                .into());
            }
        };
        let data = parse(&String::from_utf8_lossy(&answer.body)).unwrap_or(Value::Null);
        if !(200..300).contains(&answer.status) {
            let reason = reason_of(answer.reason, &data);
            return Err(ProxmoxError {
                method: method.into(),
                path: self.shown_path(path, proxied),
                status: answer.status,
                reason: if proxied {
                    classify(&reason)
                } else {
                    self.redact(&reason)
                },
                via: proxy.as_ref().map(proxy_name),
            }
            .into());
        }
        Ok(data)
    }
    pub(super) fn call(
        &self,
        method: &str,
        path: &str,
        form: Value,
        cancel: Option<&AtomicBool>,
    ) -> MachineResult<Value> {
        Ok(self.envelope(method, path, form, cancel)?["data"].clone())
    }
    pub fn next_id(&self, after: Option<i64>, cancel: Option<&AtomicBool>) -> MachineResult<i64> {
        let get = |form| id_of(&self.call("GET", "/cluster/nextid", form, cancel)?);
        let lowest = get(Value::Null)?;
        let Some(after) = after.filter(|n| lowest <= *n) else {
            return Ok(lowest);
        };
        let end = after.checked_add(99).ok_or("invalid VMID")?;
        for id in after + 1..=end {
            match get(squeal_json::object! {"vmid"=>id}) {
                Err(e)
                    if e.downcast_ref::<ProxmoxError>()
                        .is_some_and(|e| e.status == 400) =>
                {
                    ()
                }
                result => return result,
            }
        }
        Err(format!("Proxmox has no free VMID from {} to {end}", after + 1).into())
    }
}
pub(super) fn id_of(v: &Value) -> MachineResult<i64> {
    v.as_i64()
        .or_else(|| v.as_str()?.parse().ok())
        .filter(|n| *n > 0)
        .ok_or_else(|| "Proxmox answered no VMID".into())
}
