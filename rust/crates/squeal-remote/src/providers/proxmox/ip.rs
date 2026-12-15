//! The initial net0 hint, its pool fallback, and interface polling share
//! one deadline. A 401 is final; a booting guest agent is not.
use super::{
    GuestType, ProxmoxApi, ProxmoxError, ProxmoxState,
    api::list,
    timing::{bounded, check},
};
use crate::{provider::MachineResult, providers::bootstrap::pause};
use squeal_json::Value;
use std::{
    sync::atomic::AtomicBool,
    time::{Duration, Instant},
};

fn ipv4(s: &str) -> Option<u32> {
    let mut parts = s.split('.');
    let mut n = 0;
    for _ in 0..4 {
        let p = parts.next()?;
        if p.len() > 3 || !p.bytes().all(|c| c.is_ascii_digit()) {
            return None;
        }
        n = n * 256 + u32::from(p.parse::<u8>().ok()?);
    }
    parts.next().is_none().then_some(n)
}
fn inside(n: u32, cidr: &str) -> bool {
    let (base, bits) = cidr.split_once('/').unwrap_or((cidr, "32"));
    let Some(bits) = bits.parse::<u32>().ok().filter(|b| *b <= 32) else {
        return false;
    };
    ipv4(base).is_some_and(|net| (net ^ n).leading_zeros() >= bits)
}
fn net0(config: &Value) -> (Option<&str>, Option<&str>) {
    let fields = config["net0"]
        .as_str()
        .unwrap_or_default()
        .split(',')
        .filter_map(|s| s.split_once('='));
    let mac = fields.clone().map(|(_, v)| v).find(|s| {
        s.split(':').count() == 6
            && s.split(':')
                .all(|p| p.len() == 2 && p.bytes().all(|b| b.is_ascii_hexdigit()))
    });
    let name = fields.clone().find(|(k, _)| *k == "name").map(|(_, v)| v);
    (mac, name)
}
/// An explicit filter selects across interfaces, even in preference to net0.
pub fn pick_ip<'a>(
    kind: GuestType,
    interfaces: &'a Value,
    filter: Option<&str>,
    config: &Value,
) -> Option<&'a str> {
    let (mac, name) = net0(config);
    let mut first = None;
    for nic in list(interfaces) {
        let dev = nic["name"].as_str().unwrap_or_default();
        if matches!(dev, "lo" | "docker0") || dev.starts_with("br-") || dev.starts_with("veth") {
            continue;
        }
        let hw = nic[if kind == GuestType::Lxc {
            "hwaddr"
        } else {
            "hardware-address"
        }]
        .as_str();
        let preferred =
            name == Some(dev) || mac.zip(hw).is_some_and(|(a, b)| a.eq_ignore_ascii_case(b));
        let lxc = ["inet", "inet6"]
            .into_iter()
            .filter_map(|k| nic[k].as_str())
            .flat_map(str::split_whitespace)
            .filter(|_| kind == GuestType::Lxc);
        let qemu = list(&nic["ip-addresses"])
            .filter_map(|v| v["ip-address"].as_str())
            .filter(|_| kind == GuestType::Qemu);
        for addr in lxc.chain(qemu) {
            let ip = addr.split('/').next()?;
            let Some(n) = ipv4(ip) else { continue };
            if n >> 24 == 127 || n >> 16 == 0xa9fe {
                continue;
            }
            if let Some(cidr) = filter {
                if inside(n, cidr) {
                    return Some(ip);
                }
            } else if preferred {
                return Some(ip);
            } else {
                first.get_or_insert(ip);
            }
        }
    }
    first
}
fn unauthorized(e: &(dyn std::error::Error + 'static)) -> bool {
    e.downcast_ref::<ProxmoxError>()
        .is_some_and(|e| e.status == 401)
}
impl ProxmoxApi {
    pub fn discover_ip(
        &self,
        state: &ProxmoxState,
        config: Option<&Value>,
        cancel: Option<&AtomicBool>,
    ) -> MachineResult<String> {
        let ms = match state.guest_type {
            GuestType::Lxc => self.timing.lxc_ip_ms,
            GuestType::Qemu => self.timing.qemu_ip_ms,
        };
        let deadline = Instant::now() + Duration::from_millis(ms);
        let filter = self.settings.ip_filter.as_deref();
        let mut why = "the API did not answer in time".to_owned();
        let result = bounded(deadline, cancel, |cut| {
            check(Some(cut))?;
            let read;
            let hint = if let Some(c) = config {
                c
            } else {
                read = match self.inspect_config(state, Some(cut)) {
                    Err(e) if unauthorized(e.as_ref()) => return Err(e),
                    Ok(Some(v)) => v,
                    _ => Value::Null,
                };
                &read
            };
            let (mut wait, max) = self.timing.ip_poll_ms;
            loop {
                check(Some(cut))?;
                if Instant::now() >= deadline {
                    return Err("discovery deadline".into());
                }
                let result = self.interfaces(state, Some(cut));
                check(Some(cut))?;
                if Instant::now() >= deadline {
                    return Err("discovery deadline".into());
                }
                why = match result {
                    Ok(Some(list)) => {
                        if let Some(ip) = pick_ip(state.guest_type, &list, filter, hint) {
                            return Ok(ip.to_owned());
                        }
                        "no usable IPv4 address yet".into()
                    }
                    Ok(None) => "its guest agent is not running yet".into(),
                    Err(e) if unauthorized(e.as_ref()) => return Err(e),
                    Err(e) => e.to_string(),
                };
                let left = deadline
                    .saturating_duration_since(Instant::now())
                    .as_millis() as u64;
                pause(wait.min(left / 2), Some(cut))?;
                wait = wait.saturating_mul(2).min(max);
            }
        });
        check(cancel)?;
        if result.is_err() && Instant::now() >= deadline {
            let inside = filter
                .map(|s| format!(" inside ipFilter {s}"))
                .unwrap_or_default();
            return Err(format!(
                "Proxmox {} {} on {} reported no IPv4 address{inside} within {ms} ms ({why})",
                state.guest_type, state.vmid, state.node
            )
            .into());
        }
        result
    }
}
