//! Pick the credential only after resolving the route. An injecting proxy
//! can replace a placeholder, but a direct connection must have a real key.
use crate::providers::{
    config::{env_value, plain_string},
    proxy::{LocalError, local},
};
use squeal_worktree::WorktreeEnv;
use std::{
    fs::File,
    io::{self, Read},
};

pub(super) fn api_key<'a>(
    name: &str,
    proxied: bool,
    env: &'a WorktreeEnv,
) -> Result<&'a str, LocalError> {
    if name.is_empty()
        || name.starts_with(|c: char| c.is_ascii_digit())
        || name.to_ascii_lowercase().starts_with("sk_")
        || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
    {
        return Err(local("invalid Agent37 API key variable name"));
    }
    match env_value(env, name) {
        Some(key) if plain_string(key) => Ok(key),
        Some(_) => Err(local("invalid Agent37 API key")),
        None if proxied => Ok("placeholder"),
        None => Err(local(format!(
            r#"no Agent37 API key: set {name}, or reach Agent37 through a proxy that adds it ("proxy", "proxyEnv" or HTTPS_PROXY)"#
        ))),
    }
}

pub(super) fn random<const N: usize>() -> io::Result<[u8; N]> {
    let mut out = [0; N];
    File::open("/dev/urandom")?.read_exact(&mut out)?;
    Ok(out)
}
