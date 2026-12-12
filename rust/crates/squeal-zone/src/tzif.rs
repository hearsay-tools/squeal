//! TZif files (RFC 8536): the transitions of a zone, and the footer rule after the last one.

use crate::posix::{self, Rule};

/// A zone read from a TZif file: offsets in seconds east of UTC.
#[derive(Debug, Clone, PartialEq)]
pub struct Tzif {
    /// Transition times, seconds since the epoch, ascending.
    times: Vec<i64>,
    /// The offset in force from each transition.
    offsets: Vec<i64>,
    /// Time type 0's offset: local time before the first transition (RFC 8536 3.2).
    initial: i64,
    /// The rule after the last transition, from the footer.
    footer: Option<Rule>,
    /// The standard offset: the footer's, else the last standard type's.
    std: i64,
}

fn be(bytes: &[u8], at: usize, len: usize) -> Option<i64> {
    let slice = bytes.get(at..at + len)?;
    let mut v: i64 = if slice[0] & 0x80 != 0 { -1 } else { 0 };
    for b in slice {
        v = (v << 8) | i64::from(*b);
    }
    Some(v)
}

/// The six counts of a header at `at`: isut, isstd, leap, time, type, char.
fn counts(bytes: &[u8], at: usize) -> Option<[usize; 6]> {
    if bytes.get(at..at + 4)? != b"TZif" {
        return None;
    }
    let mut out = [0usize; 6];
    for (i, n) in out.iter_mut().enumerate() {
        *n = usize::try_from(be(bytes, at + 20 + 4 * i, 4)?).ok()?;
    }
    Some(out)
}

fn block_len(c: [usize; 6], time_len: usize) -> usize {
    let [isut, isstd, leap, time, types, chars] = c;
    time * time_len + time + types * 6 + chars + leap * (time_len + 4) + isstd + isut
}

impl Tzif {
    /// The zone a TZif file holds; `None` for anything else. Version 2 and later files are read
    /// from their 64-bit block and footer; leap-second records are skipped, as ICU has none.
    pub fn parse(bytes: &[u8]) -> Option<Tzif> {
        let first = counts(bytes, 0)?;
        let version = *bytes.get(4)?;
        let (c, at, time_len) = if version >= b'2' {
            let second = 44 + block_len(first, 4);
            (counts(bytes, second)?, second + 44, 8)
        } else {
            (first, 44, 4)
        };
        let [_, _, _, time_count, type_count, _] = c;
        if type_count == 0 {
            return None;
        }
        let mut times = Vec::with_capacity(time_count);
        for i in 0..time_count {
            times.push(be(bytes, at + i * time_len, time_len)?);
        }
        let idx_at = at + time_count * time_len;
        let types_at = idx_at + time_count;
        let ty = |i: usize| -> Option<(i64, bool)> {
            let base = types_at + i * 6;
            Some((be(bytes, base, 4)?, *bytes.get(base + 4)? != 0))
        };
        let mut offsets = Vec::with_capacity(time_count);
        let mut last_std = None;
        for i in 0..time_count {
            let index = usize::from(*bytes.get(idx_at + i)?);
            let (offset, dst) = ty(index.min(type_count - 1))?;
            offsets.push(offset);
            if !dst {
                last_std = Some(offset);
            }
        }
        let (initial, initial_dst) = ty(0)?;
        let footer = if version >= b'2' {
            let end = at + block_len(c, 8);
            let tail = bytes.get(end..)?;
            let text = tail.strip_prefix(b"\n")?;
            let close = text.iter().position(|b| *b == b'\n')?;
            posix::parse(&text[..close])
        } else {
            None
        };
        let std = footer
            .as_ref()
            .map(|r| r.std)
            .or(last_std)
            .unwrap_or(if initial_dst { 0 } else { initial });
        Some(Tzif {
            times,
            offsets,
            initial,
            footer,
            std,
        })
    }

    /// The offset in seconds east of UTC at `t`, seconds since the epoch.
    pub fn offset_at(&self, t: i64) -> i64 {
        let Some(last) = self.times.last() else {
            return self
                .footer
                .as_ref()
                .map_or(self.initial, |r| r.offset_at(t));
        };
        if t >= *last
            && let Some(rule) = &self.footer
        {
            return rule.offset_at(t);
        }
        match self.times.partition_point(|&s| s <= t) {
            0 => self.initial,
            n => self.offsets[n - 1],
        }
    }

    /// The standard offset, as ICU's raw offset and glibc's `timezone` read it.
    pub fn std_offset(&self) -> i64 {
        self.std
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hosts_warsaw_file_reads_its_changes() {
        let Ok(bytes) = std::fs::read("/usr/share/zoneinfo/Europe/Warsaw") else {
            return;
        };
        let zone = Tzif::parse(&bytes).expect("a TZif file");
        assert_eq!(zone.offset_at(1_774_745_999), 3600);
        assert_eq!(zone.offset_at(1_774_746_000), 7200);
        assert_eq!(zone.offset_at(-2_208_988_800), 5040);
        assert_eq!(zone.offset_at(8_640_000_000_000), 7200);
        assert_eq!(zone.std_offset(), 3600);
        assert!(Tzif::parse(b"not a zone").is_none());
    }
}
