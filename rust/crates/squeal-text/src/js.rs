//! JavaScript's number operations and text concatenation, as the text helpers use them.

use squeal_json::JsString;

/// `String(n)`: ECMAScript `Number::toString`.
pub fn num(n: f64) -> String {
    squeal_json::number(n)
}

/// `Math.round`: halves round up, toward +Infinity; `-0.4` gives `-0`.
pub fn js_round(x: f64) -> f64 {
    if !x.is_finite() || x == 0.0 {
        return x;
    }
    let floor = x.floor();
    let r = if x - floor >= 0.5 { floor + 1.0 } else { floor };
    // `Math.round(-0.4)` is `-0`: a negative argument never rounds to `+0`.
    if r == 0.0 && x < 0.0 { -0.0 } else { r }
}

/// `Math.floor`.
pub fn js_floor(x: f64) -> f64 {
    x.floor()
}

/// `Math.max(a, b)`: `NaN` when either is, and `+0` above `-0`.
pub fn js_max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        return f64::NAN;
    }
    if a == b {
        return if a.is_sign_positive() { a } else { b };
    }
    if a > b { a } else { b }
}

/// `Math.min(a, b)`: `NaN` when either is, and `-0` below `+0`.
pub fn js_min(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        return f64::NAN;
    }
    if a == b {
        return if a.is_sign_negative() { a } else { b };
    }
    if a < b { a } else { b }
}

/// `x.toFixed(digits)` (ECMA-262 `Number.prototype.toFixed`): the nearest multiple of
/// `10^-digits` by the double's exact value, a tie to the larger; `String(x)` from 1e21 up and
/// for `NaN` and the infinities; `-` before a negative value, `-0` written `0.00`.
pub fn to_fixed(x: f64, digits: usize) -> String {
    if !x.is_finite() {
        return num(x);
    }
    if x.abs() >= 1e21 {
        return num(x);
    }
    if x < 0.0 {
        return format!("-{}", to_fixed(-x, digits));
    }
    // A double's exact decimal expansion has at most 1074 fraction digits; `+ 0.0` turns `-0`,
    // which Rust writes `-0`, into `0`.
    let exact = format!("{:.1100}", x + 0.0);
    let (whole, fraction) = exact.split_once('.').unwrap_or((&exact, ""));
    let mut kept: Vec<u8> = whole.bytes().chain(fraction.bytes().take(digits)).collect();
    if fraction.as_bytes().get(digits).is_some_and(|d| *d >= b'5') {
        // Carry the rounding up through the kept digits.
        let mut i = kept.len();
        loop {
            if i == 0 {
                kept.insert(0, b'1');
                break;
            }
            i -= 1;
            if kept[i] == b'9' {
                kept[i] = b'0';
            } else {
                kept[i] += 1;
                break;
            }
        }
    }
    let text = String::from_utf8(kept).unwrap_or_default();
    if digits == 0 {
        return text;
    }
    let (w, f) = text.split_at(text.len() - digits);
    format!("{w}.{f}")
}

/// `String(n).padStart(2, "0")`.
pub fn pad2(n: f64) -> String {
    format!("{:0>2}", num(n))
}

/// A piece of a template literal: Rust text or a JavaScript string.
pub trait Piece {
    fn push_to(&self, out: &mut JsString);
}

impl Piece for str {
    fn push_to(&self, out: &mut JsString) {
        out.push_str(self);
    }
}

impl Piece for String {
    fn push_to(&self, out: &mut JsString) {
        out.push_str(self);
    }
}

impl Piece for JsString {
    fn push_to(&self, out: &mut JsString) {
        out.push_js(self);
    }
}

impl<T: Piece + ?Sized> Piece for &T {
    fn push_to(&self, out: &mut JsString) {
        (**self).push_to(out);
    }
}

/// A template literal: its pieces joined, `js![a, " and ", b]` for `` `${a} and ${b}` ``.
#[macro_export]
#[doc(hidden)]
macro_rules! js {
    ($($piece:expr),* $(,)?) => {{
        let mut out = ::squeal_json::JsString::new();
        $( $crate::js::Piece::push_to(&$piece, &mut out); )*
        out
    }};
}

/// `items.join(sep)`.
pub fn join(items: &[JsString], sep: &str) -> JsString {
    let mut out = JsString::new();
    for (i, item) in items.iter().enumerate() {
        if i > 0 {
            out.push_str(sep);
        }
        out.push_js(item);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn to_fixed_rounds_ties_up_by_the_exact_value() {
        assert_eq!(to_fixed(0.125, 2), "0.13");
        assert_eq!(to_fixed(-0.125, 2), "-0.13");
        assert_eq!(to_fixed(-0.0, 2), "0.00");
        assert_eq!(to_fixed(-0.001, 2), "-0.00");
        assert_eq!(to_fixed(1.005, 2), "1.00");
        assert_eq!(to_fixed(9.995, 2), "9.99");
        assert_eq!(to_fixed(9.996, 2), "10.00");
        assert_eq!(to_fixed(99.999, 2), "100.00");
        assert_eq!(to_fixed(1e21, 2), "1e+21");
        assert_eq!(to_fixed(f64::NAN, 2), "NaN");
        assert_eq!(to_fixed(2.5, 0), "3");
    }

    #[test]
    fn math_follows_javascript_at_zero_and_nan() {
        assert!(js_round(-0.4).is_sign_negative());
        assert_eq!(js_round(2.5), 3.0);
        assert_eq!(js_round(-2.5), -2.0);
        assert!(js_max(0.0, -0.0).is_sign_positive());
        assert!(js_max(0.0, f64::NAN).is_nan());
        assert!(js_min(0.0, -0.0).is_sign_negative());
    }
}
