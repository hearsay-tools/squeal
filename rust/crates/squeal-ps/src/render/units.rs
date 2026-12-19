//! `render-units.ts`: binary sizes, CPU percentages and elapsed times.
use crate::js::math_round;
use squeal_json::number;
use squeal_text::js::to_fixed;

pub(super) fn thousands(n: f64) -> String {
    let mut digits = number(n);
    for i in (1..digits.len()).rev().skip(2).step_by(3) {
        digits.insert(i, ',');
    }
    digits
}

pub(super) fn count(n: f64, noun: &str) -> String {
    let unit = match noun {
        _ if n == 1.0 => noun.into(),
        "test process" => "test processes".into(),
        "child" => "children".into(),
        _ => format!("{noun}s"),
    };
    format!("{} {unit}", thousands(n))
}

pub(super) fn share(n: f64) -> String {
    let pct = if n >= 10.0 {
        number(math_round(n))
    } else {
        to_fixed(n, 1)
    };
    format!("{pct}%")
}

pub(super) fn percent(n: Option<f64>) -> String {
    n.map_or_else(|| "?".into(), |x| format!("{}%", number(math_round(x))))
}

pub(super) fn cpus(n: f64) -> String {
    to_fixed(n / 100.0, 1)
}

const MIB: f64 = 1024.0 * 1024.0;
const GIB: f64 = MIB * 1024.0;

pub(super) fn bytes(n: f64, column: bool) -> String {
    if n == 0.0 {
        return "0".into();
    }
    let (value, unit) = if n >= GIB {
        (to_fixed(n / GIB, 1), "G")
    } else if n >= MIB {
        (number(math_round(n / MIB)), "M")
    } else {
        (number(math_round(n / 1024.0)), "K")
    };
    if column {
        format!("{value}{unit}")
    } else {
        format!("{value} {unit}iB")
    }
}

pub(super) fn size(n: Option<f64>) -> String {
    n.map_or_else(|| "?".into(), |n| bytes(n, true))
}

pub(super) fn of_gib(part: f64, total: f64) -> String {
    format!(
        "{} of {} GiB",
        to_fixed(part / GIB, 1),
        to_fixed(total / GIB, 1)
    )
}

pub(super) fn age(start: Option<f64>, at: f64) -> String {
    start.map_or_else(|| "?".into(), |start| duration(at - start))
}

pub(super) fn duration(ms: f64) -> String {
    let s = (ms / 1000.0).floor().max(0.0);
    let (scale, unit) = if s < 60.0 {
        (1.0, "s")
    } else if s < 6000.0 {
        (60.0, "m")
    } else if s < 172800.0 {
        (3600.0, "h")
    } else {
        (86400.0, "d")
    };
    format!("{}{unit}", number((s / scale).floor()))
}

pub(super) fn cpu_time(ms: Option<f64>) -> String {
    let Some(ms) = ms else {
        return "?".into();
    };
    let s = (ms / 1000.0).floor();
    let m = (s / 60.0).floor();
    if s < 3600.0 {
        format!("{}m{:0>2}s", number(m), number(s % 60.0))
    } else {
        format!("{}h{:0>2}m", number((s / 3600.0).floor()), number(m % 60.0))
    }
}

#[test]
fn boundary_units_and_rounding() {
    assert_eq!(count(1234567.0, "child"), "1,234,567 children");
    assert_eq!(share(1.25), "1.3%");
    assert_eq!(size(None), "?");
    assert_eq!(bytes(1.25 * GIB, false), "1.3 GiB");
    assert_eq!(age(Some(1.0), 0.0), "0s");
    assert_eq!(duration(6000000.0), "1h");
    assert_eq!(cpu_time(Some(7500000.0)), "2h05m");
}
