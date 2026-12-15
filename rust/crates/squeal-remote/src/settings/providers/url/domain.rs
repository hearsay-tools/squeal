//! Host validation needs the effect of IDNA mapping on labels and numeric syntax,
//! not a wire encoding. The interval tables are generated from Node's URL parser.
use super::{context::*, forbidden::FORBIDDEN, mapped};

fn contains(ranges: &[u32], c: char) -> bool {
    // Sorted, half-open intervals: an odd number of crossed boundaries means inside.
    ranges.partition_point(|&start| start <= c as u32) % 2 == 1
}

pub(super) fn domain(input: &str) -> Option<String> {
    let mut name = String::with_capacity(input.len());
    for c in input.chars() {
        if c.is_ascii() {
            if c.is_ascii_control() || " #%/:<>?@[\\]^|".contains(c) {
                return None;
            }
            name.push(c.to_ascii_lowercase());
        } else if contains(FORBIDDEN, c) {
            return None;
        } else if let Some(text) = mapped::ascii(c as u32) {
            name.push_str(text);
        } else if !contains(IGNORED, c) {
            name.push(c);
        }
    }
    (!name.is_empty() && name.split('.').all(valid_label)).then_some(name)
}

fn valid_label(label: &str) -> bool {
    if label.is_ascii() {
        return true;
    }
    let first = label.chars().next().expect("non-ASCII label");
    if contains(MARK, first) || label.starts_with("xn--") {
        return false;
    }
    let rtl = contains(RTL, first);
    let mut arabic = false;
    let mut european = false;
    let mut trailing_neutral = false;
    for (at, c) in label.char_indices() {
        if matches!(c, '\u{200c}' | '\u{200d}') {
            if !valid_join(&label[..at], c, &label[at + c.len_utf8()..]) {
                return false;
            }
        } else if contains(RTL, c) || contains(ARABIC_NUMBER, c) {
            if !rtl {
                return false;
            }
            arabic |= contains(ARABIC_NUMBER, c);
            trailing_neutral = false;
        } else if rtl && !contains(MARK, c) {
            if c.is_ascii_digit() || contains(EUROPEAN_NUMBER, c) {
                european = true;
                trailing_neutral = false;
            } else if c.is_ascii_punctuation() || contains(NEUTRAL, c) {
                trailing_neutral = true;
            } else {
                return false;
            }
        }
    }
    !(trailing_neutral || (arabic && european))
}

fn valid_join(left: &str, join: char, right: &str) -> bool {
    if left
        .chars()
        .next_back()
        .is_some_and(|c| contains(VIRAMA, c))
    {
        return true;
    }
    let base = |&c: &char| !contains(MARK, c);
    join == '\u{200c}'
        && left
            .chars()
            .rev()
            .find(base)
            .is_some_and(|c| contains(BEFORE_JOIN, c))
        && right
            .chars()
            .find(base)
            .is_some_and(|c| contains(AFTER_JOIN, c))
}
