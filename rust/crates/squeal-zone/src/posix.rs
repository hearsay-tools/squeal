//! POSIX `TZ` rules (`std offset [dst [offset] [,start[/time],end[/time]]]`), as a TZif file's
//! footer states the rule after its last transition (RFC 8536 3.3), and as glibc reads a `TZ`
//! that names no file (its standard offset is ICU's raw offset then; see `icu.rs`).

use crate::date::days_from_civil;

/// A transition day of the rule's year.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Day {
    /// `Jn`: day 1 to 365, February 29 never counted.
    Julian(i64),
    /// `n`: day 0 to 365, February 29 counted.
    Zero(i64),
    /// `Mm.w.d`: day `d` (0 Sunday) of week `w` (5 the last) of month `m`.
    Month(i64, i64, i64),
}

/// A transition: its day and its local time in seconds (RFC 8536 allows -167 to 167 hours).
#[derive(Debug, Clone, Copy, PartialEq)]
struct Change {
    day: Day,
    time: i64,
}

/// A parsed rule: offsets in seconds east of UTC.
#[derive(Debug, Clone, PartialEq)]
pub struct Rule {
    pub std: i64,
    dst: Option<(i64, Change, Change)>,
}

struct Cursor<'a> {
    text: &'a [u8],
    at: usize,
}

impl Cursor<'_> {
    fn peek(&self) -> Option<u8> {
        self.text.get(self.at).copied()
    }

    fn eat(&mut self, c: u8) -> bool {
        let found = self.peek() == Some(c);
        if found {
            self.at += 1;
        }
        found
    }

    /// A zone abbreviation: three or more letters, or `<` three or more of `[A-Za-z0-9+-]` `>`.
    fn name(&mut self) -> Option<()> {
        let start = self.at;
        if self.eat(b'<') {
            while self
                .peek()
                .is_some_and(|c| c.is_ascii_alphanumeric() || c == b'+' || c == b'-')
            {
                self.at += 1;
            }
            let long = self.at - start > 3;
            return (self.eat(b'>') && long).then_some(());
        }
        while self.peek().is_some_and(|c| c.is_ascii_alphabetic()) {
            self.at += 1;
        }
        (self.at - start >= 3).then_some(())
    }

    fn number(&mut self) -> Option<i64> {
        let start = self.at;
        while self.peek().is_some_and(|c| c.is_ascii_digit()) && self.at - start < 9 {
            self.at += 1;
        }
        let digits = std::str::from_utf8(&self.text[start..self.at]).ok()?;
        digits.parse().ok()
    }

    /// `[+-]hh[:mm[:ss]]` in seconds, the sign as written. Hours above `max_hours` and minutes
    /// or seconds above 59 are capped, as glibc's `compute_offset` caps them.
    fn hms(&mut self, max_hours: i64) -> Option<i64> {
        let sign = if self.eat(b'-') {
            -1
        } else {
            self.eat(b'+');
            1
        };
        let h = self.number()?;
        let m = if self.eat(b':') { self.number()? } else { 0 };
        let s = if self.eat(b':') { self.number()? } else { 0 };
        Some(sign * (h.min(max_hours) * 3600 + m.min(59) * 60 + s.min(59)))
    }

    fn change(&mut self) -> Option<Change> {
        let day = if self.eat(b'J') {
            let n = self.number()?;
            (1..=365).contains(&n).then_some(Day::Julian(n))?
        } else if self.eat(b'M') {
            let m = self.number()?;
            let w = self.eat(b'.').then(|| self.number()).flatten()?;
            let d = self.eat(b'.').then(|| self.number()).flatten()?;
            ((1..=12).contains(&m) && (1..=5).contains(&w) && (0..=6).contains(&d))
                .then_some(Day::Month(m, w, d))?
        } else {
            let n = self.number()?;
            (0..=365).contains(&n).then_some(Day::Zero(n))?
        };
        let time = if self.eat(b'/') { self.hms(167)? } else { 7200 };
        Some(Change { day, time })
    }
}

/// The standard offset glibc reads from a `TZ` that names no file (`__tzset_parse_tz`): a name
/// and an offset, in seconds east of UTC; `None` where glibc's parse fails (it reads UTC then).
pub fn std_offset(text: &[u8]) -> Option<i64> {
    let mut c = Cursor { text, at: 0 };
    c.name()?;
    // POSIX offsets are west of UTC; glibc caps hours at 24.
    let west = c.hms(24)?;
    Some(-west)
}

/// A footer rule; `None` where it does not parse whole.
pub fn parse(text: &[u8]) -> Option<Rule> {
    let mut c = Cursor { text, at: 0 };
    c.name()?;
    let std = -c.hms(24)?;
    if c.peek().is_none() {
        return Some(Rule { std, dst: None });
    }
    c.name()?;
    let dst_offset = match c.peek() {
        Some(b',') | None => std + 3600,
        _ => -c.hms(24)?,
    };
    // A footer with a daylight name always states its rule (RFC 8536 3.3).
    if !c.eat(b',') {
        return None;
    }
    let start = c.change()?;
    if !c.eat(b',') {
        return None;
    }
    let end = c.change()?;
    c.peek().is_none().then_some(Rule {
        std,
        dst: Some((dst_offset, start, end)),
    })
}

fn leap(year: i64) -> bool {
    year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)
}

/// Seconds since the epoch of local midnight of `day` in `year`.
fn midnight(day: Day, year: i64) -> i64 {
    let jan1 = days_from_civil(year, 1, 1);
    let days = match day {
        Day::Julian(n) => jan1 + n - 1 + i64::from(leap(year) && n >= 60),
        Day::Zero(n) => jan1 + n,
        Day::Month(m, w, d) => {
            let first = days_from_civil(year, m, 1);
            // 1970-01-01 was a Thursday (4).
            let weekday = (first + 4).rem_euclid(7);
            let mut day = first + (d - weekday).rem_euclid(7) + (w - 1) * 7;
            let next = if m == 12 {
                days_from_civil(year + 1, 1, 1)
            } else {
                days_from_civil(year, m + 1, 1)
            };
            while day >= next {
                day -= 7;
            }
            day
        }
    };
    days * 86_400
}

impl Rule {
    /// The offset in seconds east of UTC at `t`, seconds since the epoch.
    pub fn offset_at(&self, t: i64) -> i64 {
        let Some((dst, start, end)) = self.dst else {
            return self.std;
        };
        let year = crate::date::civil_from_days((t + self.std).div_euclid(86_400)).0;
        // A change happens at the local time of the offset in force before it.
        let begins = midnight(start.day, year) + start.time - self.std;
        let ends = midnight(end.day, year) + end.time - dst;
        let summer = if begins < ends {
            begins <= t && t < ends
        } else {
            t < ends || begins <= t
        };
        if summer { dst } else { self.std }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glibc_reads_the_standard_offset() {
        assert_eq!(std_offset(b"Foo5"), Some(-18_000));
        assert_eq!(std_offset(b"GMT+5"), Some(-18_000));
        assert_eq!(std_offset(b"UTC0"), Some(0));
        assert_eq!(std_offset(b"<+0530>-5:30"), Some(19_800));
        assert_eq!(std_offset(b"EST5EDT,M3.2.0,M11.1.0"), Some(-18_000));
        assert_eq!(std_offset(b"XXX-2YYY,M3.1.0,M10.1.0"), Some(7200));
        assert_eq!(std_offset(b"IST"), None);
        assert_eq!(std_offset(b"Squeal/No_Such_Zone"), None);
        assert_eq!(std_offset(b"AB5"), None);
    }

    #[test]
    fn a_footer_changes_at_its_local_times() {
        let warsaw = parse(b"CET-1CEST,M3.5.0,M10.5.0/3").unwrap();
        // 2026-03-29T01:00Z and 2026-10-25T01:00Z.
        assert_eq!(warsaw.offset_at(1_774_745_999), 3600);
        assert_eq!(warsaw.offset_at(1_774_746_000), 7200);
        assert_eq!(warsaw.offset_at(1_792_889_999), 7200);
        assert_eq!(warsaw.offset_at(1_792_890_000), 3600);
        // Southern: Sydney, daylight from October to April.
        let sydney = parse(b"AEST-10AEDT,M10.1.0,M4.1.0/3").unwrap();
        assert_eq!(sydney.offset_at(1_767_225_600), 39_600); // 2026-01-01
        assert_eq!(sydney.offset_at(1_782_864_000), 36_000); // 2026-07-01
        // A rule with a negative time and an angle-bracket name.
        assert!(parse(b"<-02>2<-01>,M3.5.0/-1,M10.5.0/0").is_some());
        assert!(parse(b"EST5EDT").is_none());
        assert!(parse(b"CET-1CEST,M3.5.0").is_none());
    }
}
