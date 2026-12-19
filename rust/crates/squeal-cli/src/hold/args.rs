fn duration(text: &str) -> Option<i64> {
    let (unit, digits) = text.trim().as_bytes().split_last()?;
    let factor = match unit {
        b's' => 1000,
        b'm' => 60000,
        b'h' => 3600000,
        b'd' => 86400000,
        _ => return None,
    };
    if !digits.iter().all(u8::is_ascii_digit) {
        return None;
    }
    std::str::from_utf8(digits)
        .ok()?
        .parse::<i64>()
        .ok()?
        .checked_mul(factor)
        .filter(|ms| *ms > 0)
}
pub(super) fn parse(mut args: &[String]) -> Result<(i64, &[String]), String> {
    let mut max = 3 * 3600000;
    while let Some((arg, rest)) = args.split_first() {
        if arg == "--" {
            args = rest;
            break;
        }
        if !arg.starts_with('-') {
            break;
        }
        let text = if arg == "--max" {
            args = rest.get(1..).unwrap_or_default();
            rest.first().map_or("", String::as_str)
        } else if let Some(text) = arg.strip_prefix("--max=") {
            args = rest;
            text
        } else {
            return Err(format!("unexpected argument \"{arg}\""));
        };
        max = duration(text).ok_or_else(|| {
            format!("--max takes a duration such as 90s, 30m, 2h or 1d, not \"{text}\"")
        })?;
    }
    if args.is_empty() {
        Err("expected a command to run".into())
    } else {
        Ok((max, args))
    }
}
