//! ECMAScript `Number::toString` (ECMA-262, 6.1.6.1.20), the number text of `JSON.stringify`.

/// `x` as JavaScript prints it: `3` for `3.0`, `0` for `-0`, `100000000000000000000` for `1e20`,
/// `1e+21`, `0.0000015`, `1e-7`. `NaN` and the infinities give `NaN`, `Infinity`, `-Infinity`
/// (`JSON.stringify` writes `null` for them instead; the writer does that).
pub fn number(x: f64) -> String {
    if x.is_nan() {
        return "NaN".to_owned();
    }
    if x == 0.0 {
        return "0".to_owned();
    }
    if x.is_infinite() {
        return if x > 0.0 { "Infinity" } else { "-Infinity" }.to_owned();
    }
    let sign = if x < 0.0 { "-" } else { "" };
    let (digits, n) = shortest(x.abs());
    let k = digits.len() as i32;
    let body = if k <= n && n <= 21 {
        format!("{digits}{}", "0".repeat((n - k) as usize))
    } else if 0 < n && n <= 21 {
        let (whole, fraction) = digits.split_at(n as usize);
        format!("{whole}.{fraction}")
    } else if -6 < n && n <= 0 {
        format!("0.{}{digits}", "0".repeat((-n) as usize))
    } else {
        let e_sign = if n - 1 < 0 { '-' } else { '+' };
        let e = (n - 1).abs();
        match digits.split_at(1) {
            (first, "") => format!("{first}e{e_sign}{e}"),
            (first, rest) => format!("{first}.{rest}e{e_sign}{e}"),
        }
    };
    format!("{sign}{body}")
}

/// ECMAScript's s and n for a finite positive `x` (ECMA-262 6.1.6.1.20 step 5): the fewest
/// digits that read back as `x`, and of two such candidates equally close to `x`, the even one.
/// `1.5e-6` gives `("15", -5)`.
fn shortest(x: f64) -> (String, i32) {
    // Rust's `{:e}` gives the fewest digits that read back as `x`, the closest of them; on an
    // exact tie it takes the upper one, where ECMAScript takes the even one.
    let scientific = format!("{x:e}");
    let (mantissa, exponent) = scientific
        .split_once('e')
        .expect("`{:e}` always writes an `e`");
    let digits: String = mantissa.chars().filter(|c| *c != '.').collect();
    let n = exponent
        .parse::<i32>()
        .expect("`{:e}` writes a decimal exponent")
        + 1;
    let digits = even_of_a_tie(x, &digits, n).unwrap_or(digits);
    (digits, n)
}

/// The even candidate when `digits` is odd and `x` lies exactly halfway between it and its
/// neighbour of as many digits, and that neighbour reads back as `x` too; `None` otherwise.
/// Halfway means `x`'s exact decimal value has one digit more than `digits`, a final 5.
fn even_of_a_tie(x: f64, digits: &str, n: i32) -> Option<String> {
    if !digits.ends_with(['1', '3', '5', '7', '9']) {
        return None;
    }
    let k = digits.len();
    // An exact tie has k + 1 significant digits ending in 5, so rounding to that
    // precision preserves them. Shorter decimals such as 1.5 cannot be a tie.
    let (rounded, _) = decimal(x, k);
    if rounded.len() != k + 1 || !rounded.ends_with('5') {
        return None;
    }
    // Every double's exact decimal value has at most 767 significant digits.
    let (exact, exact_n) = decimal(x, 767);
    if exact_n != n || exact.len() != k + 1 || !exact.ends_with('5') {
        return None;
    }
    let below: u64 = exact[..k].parse().ok()?;
    let other = match digits.parse::<u64>().ok()? {
        ours if ours == below => below + 1,
        ours if ours == below + 1 => below,
        _ => return None,
    };
    let other = other.to_string();
    let reads_back = format!("{other}e{}", n - k as i32).parse::<f64>().ok()? == x;
    (other.len() == k && reads_back).then_some(other)
}

/// `x`'s digits rounded to `precision + 1` significant digits, trailing zeros dropped, and its n.
fn decimal(x: f64, precision: usize) -> (String, i32) {
    let text = format!("{x:.precision$e}");
    let (mantissa, exponent) = text.split_once('e').expect("`{:e}` always writes an `e`");
    let digits: String = mantissa.chars().filter(|c| *c != '.').collect();
    let n = exponent.parse::<i32>().expect("a decimal exponent") + 1;
    (digits.trim_end_matches('0').to_owned(), n)
}

#[cfg(test)]
mod tests {
    use super::number;

    /// Spec 032 D9: the probe's cases (`research/probes/wire-and-cli-contracts/json-numbers/`)
    /// and more, each with the text Node 26.13 printed for `JSON.stringify(x)`.
    const CASES: &[(f64, &str)] = &[
        (3.0, "3"),
        (0.0, "0"),
        (-0.0, "0"),
        (0.1, "0.1"),
        (0.30000000000000004, "0.30000000000000004"),
        (1e21, "1e+21"),
        (1e20, "100000000000000000000"),
        (1e-7, "1e-7"),
        (1.5e-6, "0.0000015"),
        (9007199254740993.0, "9007199254740992"),
        (1797000653556.0, "1797000653556"),
        (12.5, "12.5"),
        (1152921504606846976.0, "1152921504606847000"),
        (5e-324, "5e-324"),
        (123456789012345680000.0, "123456789012345680000"),
        (1e-6, "0.000001"),
        (1.234e-7, "1.234e-7"),
        (0.000001234, "0.000001234"),
        (-1.5, "-1.5"),
        (1e300, "1e+300"),
        (-1e-300, "-1e-300"),
        (4.35, "4.35"),
        (1.0 / 3.0, "0.3333333333333333"),
        (999999999999999900000.0, "999999999999999900000"),
    ];

    #[test]
    fn prints_what_json_stringify_prints() {
        for (x, expected) in CASES {
            assert_eq!(number(*x), *expected, "number({x:?})");
        }
    }

    #[test]
    fn prints_the_non_finite_names() {
        assert_eq!(number(f64::NAN), "NaN");
        assert_eq!(number(f64::INFINITY), "Infinity");
        assert_eq!(number(f64::NEG_INFINITY), "-Infinity");
    }

    #[test]
    fn short_dyadics_ending_in_five_keep_their_digits() {
        for (x, expected) in [
            (1.5, "1.5"),
            (12.5, "12.5"),
            (0.125, "0.125"),
            (1.25, "1.25"),
            (2.75, "2.75"),
            (1.5e20, "150000000000000000000"),
            (1.5e21, "1.5e+21"),
        ] {
            assert_eq!(number(x), expected);
            assert_eq!(number(-x), format!("-{expected}"));
        }
    }
}
