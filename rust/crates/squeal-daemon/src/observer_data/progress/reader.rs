use super::{Git, SlowPhase, oid};
use squeal_hooks::stop::{MAX_ASKED_BYTES, MAX_ASKED_NAMES};

pub(super) struct Reader<'a>(pub(super) &'a [u8]);
impl Reader<'_> {
    pub(super) fn byte(&mut self) -> Option<u8> {
        self.0.split_off_first().copied()
    }
    pub(super) fn word(&mut self) -> Option<u64> {
        Some(u64::from_be_bytes(self.0.split_off(..8)?.try_into().ok()?))
    }
    fn count(&mut self) -> Option<usize> {
        Some(u32::from_be_bytes(self.0.split_off(..4)?.try_into().ok()?) as usize)
    }
    pub(super) fn git(&mut self) -> Option<Git> {
        Some(match self.byte()? {
            0 => None,
            1 => Some(None),
            n => {
                let bytes = self.0.split_off(..usize::from(n))?;
                if !oid(bytes) {
                    return None;
                }
                Some(Some(std::str::from_utf8(bytes).ok()?.into()))
            }
        })
    }
    pub(super) fn phase(&mut self) -> Option<(SlowPhase, Option<[u8; 65]>)> {
        let tag = self.byte()?;
        if tag == 0 {
            return Some((SlowPhase::AwaitHandoff, None));
        }
        let handoff_ms = self.word()?;
        let mark = self.0.split_off(..65)?.try_into().ok()?;
        let phase = match tag {
            1 => SlowPhase::ReadTree { handoff_ms },
            2 => {
                let since_ms = self.word()?;
                let down = self.word()?;
                let count = self.count()?;
                if count > MAX_ASKED_NAMES || count > self.0.len() / 5 {
                    return None;
                }
                let mut asked = Vec::with_capacity(count);
                let mut remaining = MAX_ASKED_BYTES;
                for _ in 0..count {
                    let n = self.count()?;
                    remaining = remaining.checked_sub(n)?;
                    let name = std::str::from_utf8(self.0.split_off(..n)?).ok()?;
                    asked.push(name.to_owned());
                }
                SlowPhase::Groups {
                    handoff_ms,
                    since_ms,
                    down_since_ms: (down != u64::MAX).then_some(down),
                    asked,
                }
            }
            _ => return None,
        };
        Some((phase, Some(mark)))
    }
}
