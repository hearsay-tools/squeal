//! Validate whole bare values before discarding metadata that layout doesn't use.
use super::Value;

pub(super) fn parse(text: &str) -> Result<Value, &'static str> {
    match text {
        "true" => return Ok(Value::Bool(true)),
        "false" => return Ok(Value::Bool(false)),
        _ => {}
    }
    let bytes = text.as_bytes();
    if bytes.get(2) == Some(&b':') {
        time(text).ok_or("invalid date")?;
    } else if bytes.get(4) == Some(&b'-') && bytes.get(7) == Some(&b'-') {
        date_time(text).ok_or("invalid date")?;
    } else {
        number(text)?;
    }
    Ok(Value::Other)
}

const INVALID_NUMBER: &str = "illegal character in numeric literal";

fn unsigned(s: &str) -> &str {
    s.strip_prefix(['+', '-']).unwrap_or(s)
}

fn number(text: &str) -> Result<(), &'static str> {
    // Non-decimal integers cannot have a sign, fraction or exponent.
    for (prefix, radix) in [("0x", 16), ("0o", 8), ("0b", 2)] {
        if let Some(value) = text.strip_prefix(prefix) {
            return integer(value, radix);
        }
    }
    let value = unsigned(text);
    if matches!(value, "inf" | "nan") {
        return Ok(());
    }
    if !value.starts_with(|c: char| c.is_ascii_digit()) {
        return Err("invalid value");
    }
    if value.starts_with('0') && value.len() > 1 && !value[1..].starts_with(['.', 'e', 'E']) {
        return Err("illegal leading zero");
    }
    if !value.contains(['.', 'e', 'E']) {
        return integer(value, 10);
    }
    let mut rest = digits(value, 10)?;
    if let Some(fraction) = rest.strip_prefix('.') {
        rest = digits(fraction, 10)?;
    }
    if let Some(exponent) = rest.strip_prefix(['e', 'E']) {
        rest = digits(unsigned(exponent), 10)?;
    }
    rest.is_empty().then_some(()).ok_or(INVALID_NUMBER)
}

// A separator needs another digit. Distinguish an illegal underscore,
// an unexpected character (including a decimal point), and end of input.
fn digits(text: &str, radix: u32) -> Result<&str, &'static str> {
    let mut needs_digit = true;
    for (i, c) in text.char_indices() {
        if c.is_digit(radix) {
            needs_digit = false;
        } else if c == '_' {
            if needs_digit {
                return Err("illegal underscore");
            }
            needs_digit = true;
        } else if needs_digit {
            return Err(INVALID_NUMBER);
        } else {
            return Ok(&text[i..]);
        }
    }
    if needs_digit {
        Err("unfinished numeric value")
    } else {
        Ok("")
    }
}

fn integer(text: &str, radix: u32) -> Result<(), &'static str> {
    if !digits(text, radix)?.is_empty() {
        return Err(INVALID_NUMBER);
    }
    // smol-toml's default Number mode rejects integers beyond MAX_SAFE_INTEGER.
    let mut value = 0u64;
    for digit in text.chars().filter_map(|c| c.to_digit(radix)) {
        value = value * u64::from(radix) + u64::from(digit);
        if value >= 1 << 53 {
            return Err("integer value cannot be represented losslessly");
        }
    }
    Ok(())
}

fn field(s: &str, width: usize) -> Option<u32> {
    if s.len() != width || !s.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    s.parse().ok()
}

fn date_time(s: &str) -> Option<()> {
    let (date, rest) = s.split_at_checked(10)?;
    let mut fields = date.split('-');
    field(fields.next()?, 4)?;
    let month = field(fields.next()?, 2)?;
    let day = field(fields.next()?, 2)?;
    // smol-toml uses JS Date, which rolls over short months within these bounds.
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    if rest.is_empty() {
        return Some(());
    }
    let clock = rest.strip_prefix(['T', 't', ' '])?;
    if let Some(local) = clock.strip_suffix(['Z', 'z']) {
        time(local)
    } else if let Some((local, offset)) = clock.split_once(['+', '-']) {
        hour_minute(offset)?;
        time(local)
    } else {
        time(clock)
    }
}

fn hour_minute(s: &str) -> Option<()> {
    let (hour, minute) = s.split_once(':')?;
    (field(hour, 2)? < 24 && field(minute, 2)? < 60).then_some(())
}

fn time(s: &str) -> Option<()> {
    let (hm, rest) = s.split_at_checked(5)?;
    hour_minute(hm)?;
    // TOML 1.1 permits omitting seconds, but only seconds may have a fraction.
    if rest.is_empty() {
        return Some(());
    }
    let seconds = rest.strip_prefix(':')?;
    let (whole, fraction) = seconds.split_at_checked(2)?;
    if field(whole, 2)? >= 60 {
        return None;
    }
    if !fraction.is_empty() {
        let digits = fraction.strip_prefix('.')?;
        if digits.is_empty() || !digits.bytes().all(|c| c.is_ascii_digit()) {
            return None;
        }
    }
    Some(())
}
