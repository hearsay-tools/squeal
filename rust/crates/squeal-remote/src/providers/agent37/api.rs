//! 026 D7.3.3. Never render a peer's reason, raw body, headers or unknown codes.
use super::{API_KEY_ENV, net::api_key, valid_instance_id};
use crate::{
    provider::MachineResult,
    providers::{
        bootstrap::pause,
        config::{owned_env, string},
        http::{Request, Trust, exchange},
        proxy::{ProxyChoice, proxy_choice_of, resolve_proxy},
    },
};
use squeal_json::{Object, Value, parse};
use squeal_worktree::WorktreeEnv;
use std::{
    fmt,
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};
use url::{Position, Url};

#[derive(Debug)]
pub struct Instance {
    pub id: String,
    pub status: String,
    pub mount_path: Option<String>,
    pub template: Option<String>,
}
impl Instance {
    pub(super) fn asleep(&self) -> bool {
        matches!(self.status.as_str(), "sleeping" | "stopped")
    }
    fn parse(body: &Value, call: &str) -> MachineResult<Self> {
        let text = |k| body.get(k)?.as_str().map(str::to_owned);
        let (Some(id), Some(status)) = (text("id"), text("status")) else {
            return Err(format!("{call} answered no instance id and status").into());
        };
        Ok(Self {
            id,
            status,
            mount_path: text("mount_path"),
            template: text("template"),
        })
    }
}
#[derive(Debug)]
pub struct Agent37Error {
    pub status: u16,
    pub code: Option<&'static str>,
    call: String,
}
impl fmt::Display for Agent37Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} answered {}", self.call, self.status)?;
        if let Some(code) = self.code {
            write!(f, " ({code})")?;
        }
        Ok(())
    }
}
impl std::error::Error for Agent37Error {}
fn code(body: &Value) -> Option<&'static str> {
    let value = body.get("error")?.get("code")?.as_str()?;
    [
        "bad_request",
        "conflict",
        "forbidden",
        "insufficient_balance",
        "internal_error",
        "invalid_request",
        "method_not_allowed",
        "not_found",
        "quota_exceeded",
        "rate_limited",
        "service_unavailable",
        "try_again",
        "unauthorized",
    ]
    .into_iter()
    .find(|&s| s == value)
}

pub struct Agent37Api {
    base: Url,
    key_env: String,
    proxy: ProxyChoice,
    env: WorktreeEnv,
    pub retry_ms: u64,
    pub retries: u32,
}
impl Agent37Api {
    pub fn new(c: &Object, env: &WorktreeEnv) -> MachineResult<Self> {
        let mut base = Url::parse(string(c, "apiBaseUrl").unwrap_or("https://api.agent37.com"))?;
        if !matches!(base.scheme(), "http" | "https")
            || !base.has_host()
            || !base.username().is_empty()
        {
            return Err("invalid Agent37 API base URL".into());
        }
        // The settings validator, like Node, checks username only. Retain
        // only the origin and path, never URL userinfo, query or fragment.
        base.set_password(None)
            .map_err(|_| "invalid Agent37 API base URL")?;
        base.set_query(None);
        base.set_fragment(None);
        Ok(Self {
            base,
            key_env: string(c, "apiKeyEnv").unwrap_or(API_KEY_ENV).into(),
            proxy: proxy_choice_of(c)?,
            env: owned_env(env),
            retry_ms: 2000,
            retries: 20,
        })
    }
    fn call(
        &self,
        method: &str,
        path: &str,
        payload: Option<&str>,
        cancel: Option<&AtomicBool>,
    ) -> MachineResult<Option<Value>> {
        if cancel.is_some_and(|c| c.load(Ordering::Acquire)) {
            return Err("stopped: the daemon's exit began".into());
        }
        let base = &self.base;
        let host = base.host_str().unwrap().trim_matches(['[', ']']);
        let port = base.port_or_known_default().unwrap();
        let trust = (base.scheme() == "https").then_some(Trust::System);
        let proxy = if trust.is_some() {
            resolve_proxy(host, port, &self.proxy, &self.env)?
        } else {
            None
        };
        let auth = format!(
            "Bearer {}",
            api_key(&self.key_env, proxy.is_some(), &self.env)?
        );
        let target = format!("{}{path}", base.path().trim_end_matches('/'));
        let timeout = Duration::from_secs(if payload.is_some() { 300 } else { 60 });
        let retries = if method == "POST" && payload.is_none() {
            self.retries
        } else {
            0
        };
        let mut attempt = 0;
        loop {
            let mut req = Request::new(host, port, method, &target);
            req.headers = vec![
                ("Host", &base[Position::BeforeHost..Position::AfterPort]),
                ("Authorization", &auth),
                ("Accept", "application/json"),
            ];
            if let Some(payload) = payload {
                req.headers.push(("Content-Type", "application/json"));
                req.body = Some(payload.as_bytes());
            } else if method == "POST" {
                req.body = Some(&[]);
            }
            let response = exchange(
                req,
                trust.as_ref(),
                proxy.as_ref(),
                &self.env,
                timeout,
                cancel,
            )?;
            let status = response.status;
            if status == 404 && matches!(method, "GET" | "DELETE") {
                return Ok(None);
            }
            let body = parse(&String::from_utf8_lossy(&response.body)).unwrap_or(Value::Null);
            if (200..300).contains(&status) {
                return Ok(Some(body));
            }
            let code = code(&body);
            if status != 409 || code != Some("try_again") || attempt >= retries {
                return Err(Agent37Error {
                    status,
                    code,
                    call: format!("Agent37 {method} {path}"),
                }
                .into());
            }
            attempt += 1;
            pause(self.retry_ms, cancel)?;
        }
    }
    pub fn inspect(
        &self,
        id: &str,
        cancel: Option<&AtomicBool>,
    ) -> MachineResult<Option<Instance>> {
        let path = path(id)?;
        self.call("GET", &path, None, cancel)?
            .map(|v| Instance::parse(&v, &format!("Agent37 GET {path}")))
            .transpose()
    }
    /// A create is never cancelled in flight. Its answer holds the only ID for cleanup.
    pub fn create(&self, body: &Value) -> MachineResult<Instance> {
        self.post_instance("/v1/instances", Some(&squeal_json::to_string(body)), None)
    }
    pub fn start(&self, id: &str, cancel: Option<&AtomicBool>) -> MachineResult<Instance> {
        self.post_instance(&format!("{}/start", path(id)?), None, cancel)
    }
    fn post_instance(
        &self,
        path: &str,
        payload: Option<&str>,
        cancel: Option<&AtomicBool>,
    ) -> MachineResult<Instance> {
        let body = self
            .call("POST", path, payload, cancel)?
            .unwrap_or(Value::Null);
        Instance::parse(&body, &format!("Agent37 POST {path}"))
    }
    pub fn sleep(&self, id: &str) -> MachineResult<()> {
        self.call("POST", &format!("{}/sleep", path(id)?), None, None)?;
        Ok(())
    }
    pub fn remove(&self, id: &str, cancel: Option<&AtomicBool>) -> MachineResult<bool> {
        Ok(self.call("DELETE", &path(id)?, None, cancel)?.is_some())
    }
}
fn path(id: &str) -> MachineResult<String> {
    if !valid_instance_id(id) {
        return Err("invalid Agent37 instance id".into());
    }
    Ok(format!("/v1/instances/{id}"))
}
