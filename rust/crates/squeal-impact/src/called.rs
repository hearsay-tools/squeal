//! A hit at 1:0 might just be module evaluation. Only a span enclosing
//! every other entry and the last executable line can be the top level.
use crate::{items, model::*, text};
use squeal_json::Value;

pub const STATES: [&str; 6] = [
    "called",
    "loadedOnly",
    "notLoaded",
    "outside",
    "noRecord",
    "unknown",
];
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum State {
    Called,
    Loaded,
    NotLoaded,
    Outside,
    Missing,
    Unknown,
}
impl State {
    pub fn name(self) -> &'static str {
        STATES[self as usize]
    }
}

/// Last set bit (1-based), scanning the record's base64 without allocating.
fn last_line(text: &str) -> i64 {
    let (mut buffer, mut bits, mut offset, mut last) = (0u16, 0, 0, 0);
    for c in text.bytes() {
        let digit = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            b'=' => break,
            _ => continue,
        };
        buffer = (buffer << 6) | u16::from(digit);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            let byte = (buffer >> bits) as u8;
            offset += 8;
            if byte != 0 {
                last = offset - i64::from(byte.leading_zeros());
            }
        }
    }
    last
}

pub fn classify(source: &Value, first_line: impl FnOnce() -> Option<bool>) -> State {
    let entries = items(&source["functions"]);
    let hit = |v: &&Value| v[4] == 1;
    if !entries.iter().any(|e| hit(&e)) {
        return State::Loaded;
    }
    let end = |v: &Value| {
        (
            v[2].as_i64().unwrap_or_default(),
            v[3].as_i64().unwrap_or_default(),
        )
    };
    let last = last_line(text(&source["lines"]));
    let longest = entries.iter().map(end).max();
    let top = |v: &&Value| v[0] == 1 && v[1] == 0 && end(v).0 >= last && Some(end(v)) == longest;
    if entries.iter().filter(hit).any(|e| !top(&e)) {
        return State::Called;
    }
    if entries.len() == 1 {
        return if first_line() == Some(false) {
            State::Loaded
        } else {
            State::Unknown
        };
    }
    if entries.iter().filter(hit).count() > 1 {
        State::Unknown
    } else {
        State::Loaded
    }
}

impl Test {
    pub fn state(&self, p: Id) -> State {
        if p == self.path {
            return State::Called;
        }
        if !self.coverage.record {
            return self.coverage.missing;
        }
        self.coverage.states.get(&p).copied().unwrap_or_else(|| {
            if self.bits(p) & (IMPORT | UNWALKED) != 0 {
                State::NotLoaded
            } else {
                State::Outside
            }
        })
    }
}

#[cfg(test)]
#[test]
fn first_line_hit_is_not_necessarily_a_call() {
    assert_eq!(last_line("BQI="), 10);
    for (spans, want) in [
        ("[[1,0,1,31,1]]", State::Called),
        ("[[1,0,2,18,1]]", State::Unknown),
        ("[[1,0,2,18,1],[1,0,2,18,0]]", State::Loaded),
        ("[[1,0,2,18,1],[1,0,2,18,1]]", State::Unknown),
    ] {
        let value =
            squeal_json::object! {"functions"=>squeal_json::parse(spans).unwrap(),"lines"=>"Aw=="};
        assert_eq!(classify(&value, || None), want);
    }
}
