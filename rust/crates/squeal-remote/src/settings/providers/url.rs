//! The subset of URL fields the provider validators inspect. No DNS or networking.
use std::net::Ipv6Addr;
mod context;
mod domain;
mod forbidden;
mod mapped;

struct Http<'a> {
    https: bool,
    password: bool,
    suffix: &'a str,
    path: &'a str,
}

fn parse(input: &str) -> Option<Http<'_>> {
    if !super::plain(input) {
        return None;
    }
    let (scheme, rest) = input.trim_matches(' ').split_once(':')?;
    let https = scheme.eq_ignore_ascii_case("https");
    if !https && !scheme.eq_ignore_ascii_case("http") {
        return None;
    }
    let rest = rest.trim_start_matches(['/', '\\']);
    let (authority, tail) = rest.split_at(rest.find(['/', '\\', '?', '#']).unwrap_or(rest.len()));
    let (credentials, host) = authority.rsplit_once('@').unwrap_or(("", authority));
    let (username, password) = credentials.split_once(':').unwrap_or((credentials, ""));
    if !username.is_empty() || host.is_empty() {
        return None;
    }
    let port = if let Some(ip) = host.strip_prefix('[') {
        let (ip, after) = ip.split_once(']')?;
        ip.parse::<Ipv6Addr>().ok()?;
        if after.is_empty() {
            ""
        } else {
            after.strip_prefix(':')?
        }
    } else {
        let (name, port) = host.split_once(':').unwrap_or((host, ""));
        if !valid_host(name) {
            return None;
        }
        port
    };
    if !port.is_empty()
        && (!port.bytes().all(|b| b.is_ascii_digit()) || port.parse::<u16>().is_err())
    {
        return None;
    }
    let (path, suffix) = tail.split_at(tail.find(['?', '#']).unwrap_or(tail.len()));
    Some(Http {
        https,
        password: !password.is_empty(),
        suffix,
        path,
    })
}

fn valid_host(name: &str) -> bool {
    let mut bytes = name.bytes();
    let mut decoded = Vec::new();
    while let Some(b) = bytes.next() {
        if b == b'%' {
            let mut hex = || bytes.next().and_then(|b| char::from(b).to_digit(16));
            let (Some(a), Some(b)) = (hex(), hex()) else {
                return false;
            };
            decoded.push((16 * a + b) as u8);
        } else {
            decoded.push(b);
        }
    }
    let Some(s) = std::str::from_utf8(&decoded).ok().and_then(domain::domain) else {
        return false;
    };
    // URL parses a host ending in a number as IPv4, including short forms.
    let parts: Vec<_> = s.strip_suffix('.').unwrap_or(&s).split('.').collect();
    let last = parts.last().copied().unwrap_or_default();
    // The syntax test precedes conversion. Even a hex integer too large for u64
    // forces the whole domain through IPv4 validation, where overflow is an error.
    let numeric = !last.is_empty() && last.bytes().all(|b| b.is_ascii_digit())
        || last
            .strip_prefix("0x")
            .is_some_and(|digits| digits.bytes().all(|b| b.is_ascii_hexdigit()));
    if !numeric {
        return true;
    }
    parts.len() <= 4
        && parts.iter().enumerate().all(|(i, s)| {
            ipv4_part(s).is_some_and(|n| {
                if i + 1 == parts.len() {
                    n < 1u64 << (8 * (4 - i))
                } else {
                    n < 256
                }
            })
        })
}

fn ipv4_part(s: &str) -> Option<u64> {
    if s.is_empty() {
        return None;
    }
    let (digits, radix) = if let Some(part) = s.strip_prefix("0x") {
        (part, 16)
    } else if let Some(part) = s.strip_prefix('0') {
        (part, 8)
    } else {
        (s, 10)
    };
    if digits.is_empty() {
        Some(0)
    } else if digits.starts_with('+') {
        None
    } else {
        u64::from_str_radix(digits, radix).ok()
    }
}

impl Http<'_> {
    fn clean(&self) -> bool {
        !self.password && matches!(self.suffix, "" | "?" | "#" | "?#")
    }
}

pub(super) fn api_base(s: &str) -> bool {
    parse(s).is_some()
}

pub(super) fn secure(s: &str) -> bool {
    parse(s).is_some_and(|u| u.https && u.clean())
}

pub(super) fn proxy(s: &str) -> bool {
    parse(s).is_some_and(|u| {
        if !u.clean() {
            return false;
        }
        let mut depth: usize = 0;
        for part in u.path.split(['/', '\\']).skip(1) {
            match part.to_ascii_lowercase().as_str() {
                "." | "%2e" => (),
                ".." | "%2e." | ".%2e" | "%2e%2e" => depth = depth.saturating_sub(1),
                _ => depth += 1,
            }
        }
        depth == 0 || (depth == 1 && u.path.ends_with(['/', '\\']))
    })
}
