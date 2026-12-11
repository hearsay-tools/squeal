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
    // Rust's `{:e}` gives the shortest digits that round-trip, the closest one on a tie, which is
    // what the specification's k and s are: `1.5e-6` holds s = 15, k = 2, n = -5.
    let scientific = format!("{:e}", x.abs());
    let (mantissa, exponent) = scientific
        .split_once('e')
        .expect("`{:e}` always writes an `e`");
    let digits: String = mantissa.chars().filter(|c| *c != '.').collect();
    let exponent: i32 = exponent.parse().expect("`{:e}` writes a decimal exponent");
    let k = digits.len() as i32;
    let n = exponent + 1;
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
}
