//! Explicit proxy choices never fall back to a direct connection (026 D7.3.1).
pub(crate) mod roots;
mod tunnel;
use super::config::{env_value, plain_string, string};
pub use roots::trusted_roots;
use squeal_json::{Object, Value};
use squeal_worktree::WorktreeEnv;
use std::{error::Error, fmt, io};
pub use tunnel::connect_through;
use url::Url;

/// Construct only with local diagnostics. Do not copy peer or credential text here.
#[derive(Debug, PartialEq, Eq)]
pub enum LocalError {
    Message(String),
    FingerprintMismatch { expected: String, actual: String },
}
impl fmt::Display for LocalError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Message(s) => f.write_str(s),
            Self::FingerprintMismatch { expected, actual } => write!(
                f,
                "certificate fingerprint {actual} does not match \"tls.fingerprint\" {expected}; nothing was sent"
            ),
        }
    }
}
impl Error for LocalError {}
pub(crate) fn local(s: impl Into<String>) -> LocalError {
    LocalError::Message(s.into())
}
pub fn safe_reason(e: &(dyn Error + 'static)) -> String {
    if let Some(local) = e.downcast_ref::<LocalError>() {
        return local.to_string();
    }
    let Some(io) = e.downcast_ref::<io::Error>() else {
        return "connection failed".into();
    };
    if let Some(err) = io.get_ref().and_then(|e| e.downcast_ref::<rustls::Error>()) {
        return match err {
            rustls::Error::InvalidCertificate(
                rustls::CertificateError::NotValidForNameContext { .. }
                | rustls::CertificateError::NotValidForName,
            ) => "untrusted certificate (ERR_TLS_CERT_ALTNAME_INVALID)",
            rustls::Error::InvalidCertificate(_) => "untrusted certificate (CERT_UNTRUSTED)",
            _ => "TLS connection failed",
        }
        .into();
    }
    match io.kind() {
        io::ErrorKind::ConnectionRefused => "ECONNREFUSED",
        io::ErrorKind::ConnectionReset => "ECONNRESET",
        io::ErrorKind::BrokenPipe => "EPIPE",
        io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock => "ETIMEDOUT",
        _ => "connection failed",
    }
    .into()
}
impl From<io::Error> for LocalError {
    fn from(e: io::Error) -> Self {
        local(safe_reason(&e))
    }
}

#[derive(Clone, Default, PartialEq, Eq)]
pub enum ProxyChoice {
    #[default]
    Environment,
    Direct,
    Literal(String),
    Variable(String),
}
pub fn clean_proxy_url(s: &str) -> bool {
    plain_string(s)
        && Url::parse(s).is_ok_and(|u| {
            matches!(u.scheme(), "http" | "https")
                && u.has_host()
                && u.username().is_empty()
                && u.password().is_none()
                && u.path() == "/"
                && u.query().unwrap_or_default().is_empty()
                && u.fragment().unwrap_or_default().is_empty()
        })
}
fn valid_name(s: &str) -> bool {
    !s.is_empty()
        && !s.as_bytes()[0].is_ascii_digit()
        && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}
pub fn proxy_keys_problem(c: &Object) -> Option<&'static str> {
    let p = c.get("proxy").filter(|v| !v.is_null());
    let e = c.get("proxyEnv").filter(|v| !v.is_null());
    if p.is_some_and(|v| v.as_bool() != Some(false) && !v.as_str().is_some_and(clean_proxy_url)) {
        return Some(
            r#""proxy" must be false, null or an http: or https: URL with no credential, such as "http://proxy.example:3128" (put a proxy credential in the variable "proxyEnv" names)"#,
        );
    }
    if e.is_some_and(|v| !v.as_str().is_some_and(valid_name)) {
        return Some(
            r#""proxyEnv" must name an environment variable, such as "SQUEAL_PROXY" (never the proxy URL itself)"#,
        );
    }
    (p.is_some() && e.is_some()).then_some(r#""proxy" and "proxyEnv" cannot both be set: use one"#)
}
pub fn proxy_choice_of(c: &Object) -> Result<ProxyChoice, LocalError> {
    if let Some(problem) = proxy_keys_problem(c) {
        return Err(local(problem));
    }
    Ok(if let Some(e) = string(c, "proxyEnv") {
        ProxyChoice::Variable(e.into())
    } else if let Some(p) = string(c, "proxy") {
        ProxyChoice::Literal(p.into())
    } else if c.get("proxy").and_then(Value::as_bool) == Some(false) {
        ProxyChoice::Direct
    } else {
        ProxyChoice::Environment
    })
}
pub fn bypasses_proxy(host: &str, port: u16, env: &WorktreeEnv) -> bool {
    let list = env_value(env, "no_proxy")
        .or_else(|| env_value(env, "NO_PROXY"))
        .unwrap_or_default();
    let host = host.trim_matches(['[', ']']).to_lowercase();
    list.split(|c: char| c == ',' || c.is_whitespace())
        .any(|raw| {
            if raw == "*" {
                return true;
            }
            let entry = raw.to_lowercase();
            let (domain, filter) = if let Some((name, n)) = entry.rsplit_once(':')
                && (!name.contains(':') || name.ends_with(']'))
                && !n.is_empty()
                && n.bytes().all(|b| b.is_ascii_digit())
            {
                (name, Some(n))
            } else {
                (entry.as_str(), None)
            };
            if filter.is_some_and(|n| n.parse::<u16>() != Ok(port)) {
                return false;
            }
            let name = domain
                .strip_prefix("*.")
                .or_else(|| domain.strip_prefix('.'))
                .unwrap_or(domain)
                .trim_matches(['[', ']']);
            !name.is_empty() && (host == name || host.ends_with(&format!(".{name}")))
        })
}
pub fn resolve_proxy(
    host: &str,
    port: u16,
    choice: &ProxyChoice,
    env: &WorktreeEnv,
) -> Result<Option<Url>, LocalError> {
    let (label, value) = match choice {
        ProxyChoice::Direct => return Ok(None),
        ProxyChoice::Variable(key) => {
            if !valid_name(key) {
                return Err(local("invalid proxy variable name"));
            }
            let Some(value) = env_value(env, key) else {
                return Err(local(format!(
                    "proxy: environment variable {key} (named by \"proxyEnv\") is not set; Squeal does not connect directly in its place"
                )));
            };
            (key.as_str(), value)
        }
        ProxyChoice::Literal(s) => {
            if !clean_proxy_url(s) {
                return Err(local(
                    "\"proxy\" must be an http: or https: URL with no credential",
                ));
            }
            ("\"proxy\"", s.as_str())
        }
        ProxyChoice::Environment => {
            if bypasses_proxy(host, port, env) {
                return Ok(None);
            }
            let Some(v) = env_value(env, "https_proxy").or_else(|| env_value(env, "HTTPS_PROXY"))
            else {
                return Ok(None);
            };
            ("HTTPS_PROXY", v)
        }
    };
    let url = if value.contains("://") {
        Url::parse(value)
    } else {
        Url::parse(&format!("http://{value}"))
    }
    .map_err(|_| local(format!("{label} is not a URL")))?;
    if !matches!(url.scheme(), "http" | "https") {
        return Err(local(format!(
            "{label} must be an http: or https: URL, not {}:",
            url.scheme()
        )));
    }
    Ok(Some(url))
}
pub fn proxy_name(proxy: &Url) -> String {
    format!(
        "{}:{}",
        proxy.host_str().unwrap_or_default(),
        proxy.port_or_known_default().unwrap_or(0)
    )
}
