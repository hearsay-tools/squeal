//! Grow the root disk only. Boot order may also contain NICs and CD drives.
use super::{GuestType, ProxmoxApi, ProxmoxState};
use crate::provider::MachineResult;
use squeal_json::Value;
use std::sync::atomic::AtomicBool;

pub fn size_gb_of(value: &str) -> Option<f64> {
    value.split(',').find_map(|field| {
        let (key, amount) = field.split_once('=')?;
        if !key.eq_ignore_ascii_case("size") {
            return None;
        }
        let (unit, digits) = amount.as_bytes().split_last()?;
        let scale = match unit.to_ascii_uppercase() {
            b'K' => 1. / 1048576.,
            b'M' => 1. / 1024.,
            b'G' => 1.,
            b'T' => 1024.,
            _ => return None,
        };
        let digits = std::str::from_utf8(digits).ok()?;
        if digits
            .split('.')
            .any(|p| p.is_empty() || !p.bytes().all(|b| b.is_ascii_digit()))
        {
            return None;
        }
        Some(digits.parse::<f64>().ok()? * scale)
    })
}
pub fn root_disk_of(kind: GuestType, config: &Value) -> Option<&str> {
    if kind == GuestType::Lxc {
        return Some("rootfs");
    }
    let order = config["boot"]
        .as_str()
        .and_then(|s| s.split_once("order="))
        .and_then(|(_, v)| v.split(',').next())
        .unwrap_or_default();
    config["bootdisk"]
        .as_str()
        .into_iter()
        .chain(order.split(';'))
        .chain(["scsi0", "virtio0", "sata0", "ide0"])
        .find(|&key| {
            ["scsi", "virtio", "sata", "ide"].iter().any(|prefix| {
                key.strip_prefix(prefix)
                    .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
            }) && config[key]
                .as_str()
                .is_some_and(|s| !s.contains("media=cdrom") && !s.contains("cloudinit"))
        })
}
impl ProxmoxApi {
    pub fn grow_disk(
        &self,
        state: &ProxmoxState,
        gb: i64,
        cancel: Option<&AtomicBool>,
    ) -> MachineResult<()> {
        let cfg = self.inspect_config(state, cancel)?.unwrap_or(Value::Null);
        let device = root_disk_of(state.guest_type, &cfg)
            .and_then(|d| Some((d, size_gb_of(cfg[d].as_str()?)?)));
        let Some((disk, size)) = device else {
            return Err(format!(
                "Proxmox {} {}: no root disk of known size to grow to {gb} GiB",
                state.guest_type, state.vmid
            )
            .into());
        };
        if gb as f64 <= size {
            return Ok(());
        }
        self.retry_task(&state.node, self.timing.config_retries, cancel, || {
            self.resize_disk(state, disk, &format!("{gb}G"))
        })
    }
}
