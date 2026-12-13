use super::*;
use crate::observer_time::Domain;

// v1: fixed widths. The first 32 bytes identify the clock domain for 192.
pub(crate) fn clock_bytes(e: Evidence) -> Option<[u8; 64]> {
    let mut bytes = [0; 64];
    bytes[..16].copy_from_slice(&e.domain.boot);
    let fields = [
        e.domain.dev,
        e.domain.ino,
        e.origin_ns,
        e.epoch_ms,
        e.started_ms,
        e.expiry_ns().ok()?,
    ];
    for (field, slot) in fields.into_iter().zip(bytes[16..].as_chunks_mut::<8>().0) {
        slot.copy_from_slice(&field.to_be_bytes());
    }
    Some(bytes)
}

pub(crate) fn read_clock(bytes: &[u8]) -> Option<Evidence> {
    let bytes: &[u8; 64] = bytes.try_into().ok()?;
    let mut fields = bytes[16..]
        .as_chunks::<8>()
        .0
        .iter()
        .copied()
        .map(u64::from_be_bytes);
    let e = Evidence {
        domain: Domain {
            boot: bytes[..16].try_into().ok()?,
            dev: fields.next()?,
            ino: fields.next()?,
        },
        origin_ns: fields.next()?,
        epoch_ms: fields.next()?,
        started_ms: fields.next()?,
    };
    (e.expiry_ns().ok()? == fields.next()?).then_some(e)
}

impl Original {
    /// Call again for each issue, burn or private terminal operation. No SQL or
    /// locks over the OS clock probes. Earlier `sampled` can only shorten 192's budget.
    pub(crate) fn sample(&self) -> Option<observer::Binding> {
        let sampled = Instant::now();
        let e = self.clock;
        let now_ns = e.resume(e.origin_ns).ok()?.freeze_ns().ok()?;
        Some(observer::Binding {
            digest: self.binding.bytes(),
            boot: e.domain.boot,
            clock: sha256(&[&clock_bytes(e)?[..32]]),
            now_ns,
            expires_ns: e.expiry_ns().ok()?,
            sampled,
        })
    }
}
