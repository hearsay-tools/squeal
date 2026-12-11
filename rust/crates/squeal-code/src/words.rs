//! The words and number texts `squeal code` prints, as TypeScript writes them
//! (`src/core/text.ts`, `src/core/delivery/code-format.ts`, `code-runners.ts`,
//! `code-coverage-words.ts`).

use squeal_json::Value;

use crate::store::CodeCheck;

/// `plural`: `1 function`, `2 functions`, `0 files`.
pub fn plural(count: i64, word: &str) -> String {
    format!("{count} {word}{}", if count == 1 { "" } else { "s" })
}

/// A JavaScript number as a template literal prints it (`Number::toString`).
pub fn num(x: f64) -> String {
    squeal_json::number(x)
}

/// `String(value)` for a JSON value: a template literal's text of it.
pub fn js_string(value: &Value) -> String {
    match value {
        Value::Null => "null".to_owned(),
        Value::Bool(b) => b.to_string(),
        Value::Int(n) => num(*n as f64),
        Value::Real(x) => num(*x),
        Value::String(s) => s.to_string_lossy().into_owned(),
        Value::Array(items) => items
            .iter()
            .map(|v| {
                if v.is_null() {
                    String::new()
                } else {
                    js_string(v)
                }
            })
            .collect::<Vec<_>>()
            .join(","),
        Value::Object(_) => "[object Object]".to_owned(),
    }
}

/// `Math.round`: halves round up, toward +Infinity.
pub fn js_round(x: f64) -> f64 {
    let floor = x.floor();
    if x - floor >= 0.5 { floor + 1.0 } else { floor }
}

/// `x.toFixed(1)`: the nearest tenth, a tie to the larger, by the double's exact value.
pub fn to_fixed_1(x: f64) -> String {
    if !x.is_finite() || x.abs() >= 1e21 {
        return num(x);
    }
    if x < 0.0 {
        let positive = to_fixed_1(-x);
        return format!("-{positive}");
    }
    // A double's exact decimal expansion has at most 1074 fraction digits.
    let exact = format!("{x:.1100}");
    let (whole, fraction) = exact.split_once('.').unwrap_or((&exact, ""));
    let tenths: u32 = fraction.as_bytes()[0].wrapping_sub(b'0').into();
    let rest = &fraction[1..];
    let round_up = rest.as_bytes().first().is_some_and(|d| *d >= b'5');
    let mut scaled: u128 = whole.parse::<u128>().unwrap_or(0) * 10 + u128::from(tenths);
    if round_up {
        scaled += 1;
    }
    format!("{}.{}", scaled / 10, scaled % 10)
}

/// `functionName`: `name`, or `name (occurrence 2)` for the second of a name in its file.
pub fn function_name(check: &CodeCheck) -> String {
    if check.occurrence == 0 {
        check.qualified_name.clone()
    } else {
        format!(
            "{} (occurrence {})",
            check.qualified_name,
            check.occurrence + 1
        )
    }
}

/// `runnerName`: the name Squeal's texts give a runner, the stored one for a runner it does not
/// describe.
pub fn runner_name(runner: &Value) -> Value {
    let name = match runner.as_str() {
        Some("vitest") => "Vitest",
        Some("node-test") => "node:test",
        Some("pytest") => "pytest",
        Some("jest") => "Jest",
        _ => return runner.clone(),
    };
    Value::from(name)
}

/// `joined(names, "and")`: `a`, `a and b`, `a, b and c`.
fn joined_and(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// `noCoverageWords`: `node:test gives no coverage`, `node:test and pytest give no coverage`.
pub fn no_coverage_words(names: &[Value]) -> String {
    let names: Vec<String> = names.iter().map(js_string).collect();
    let verb = if names.len() == 1 { "gives" } else { "give" };
    format!("{} {verb} no coverage", joined_and(&names))
}

/// `toldOverWords`: `2 functions over 20, 1 over CRAP 30 and 3 untested,`. Each part is a count
/// and its words; the first count names `function`.
pub fn told_over_words(parts: &[(i64, String)]) -> String {
    let mut words: Vec<String> = parts
        .iter()
        .enumerate()
        .map(|(i, (n, what))| {
            let n = if i == 0 {
                plural(*n, "function")
            } else {
                n.to_string()
            };
            format!("{n} {what}")
        })
        .collect();
    let last = words.pop().unwrap_or_default();
    if words.is_empty() {
        last
    } else {
        format!("{} and {last},", words.join(", "))
    }
}

const NOT_RUN: &str = "no test runs it in the test's own thread";
const NOT_RUN_CHILDREN: &str =
    "no test runs it, in the test's own thread or in a process or thread the test starts";
const UNMEASURED: &str = "Squeal does not measure worker threads or child processes.";
const LOWER_BOUND: &str = "Squeal counts what the processes and threads a test starts run as a lower bound: a process that is killed, outlives its test file or gets an environment without NODE_V8_COVERAGE is not counted.";

/// `untested(children)`.
pub fn untested(children: bool) -> String {
    format!(
        "untested: {}",
        if children { NOT_RUN_CHILDREN } else { NOT_RUN }
    )
}

/// `tested(children)`.
pub fn tested(children: bool) -> &'static str {
    if children {
        "a test runs it, in the test's own thread or in a process or thread the test starts"
    } else {
        "a test runs it in its own thread"
    }
}

/// `MEASURED` or `MEASURED_CHILDREN`: what coverage counts, after a failing part.
pub fn measured(children: bool) -> String {
    if children {
        format!(
            "  Coverage counts what ran in the test's own thread and in the processes and threads it started. {LOWER_BOUND}"
        )
    } else {
        format!("  Coverage counts what ran in the test's own thread. {UNMEASURED}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn to_fixed_rounds_ties_up_by_the_exact_value() {
        let cases = [
            (0.25, "0.3"),
            (0.35, "0.3"),
            (2.5, "2.5"),
            (30.5625, "30.6"),
            (1.05, "1.1"),
            (1.15, "1.1"),
            (-0.04, "-0.0"),
            (0.0, "0.0"),
            (99.96, "100.0"),
            (1e21, "1e+21"),
        ];
        for (x, text) in cases {
            assert_eq!(to_fixed_1(x), text, "{x}");
        }
    }

    #[test]
    fn rounds_and_words_as_typescript() {
        assert_eq!(
            (js_round(2.5), js_round(2.4999), js_round(511.5)),
            (3.0, 2.0, 512.0)
        );
        assert_eq!(plural(1, "file"), "1 file");
        assert_eq!(plural(-1, "file"), "-1 files");
        let parts = [(2, "over CRAP 30".to_owned()), (1, "untested".to_owned())];
        assert_eq!(
            told_over_words(&parts),
            "2 functions over CRAP 30 and 1 untested,"
        );
        assert_eq!(told_over_words(&parts[..1]), "2 functions over CRAP 30");
        let names = [
            Value::from("node:test"),
            Value::from("pytest"),
            Value::from("Jest"),
        ];
        assert_eq!(
            no_coverage_words(&names),
            "node:test, pytest and Jest give no coverage"
        );
        assert_eq!(
            no_coverage_words(&names[..1]),
            "node:test gives no coverage"
        );
        assert_eq!(js_string(&squeal_json::array![1, "a", Value::Null]), "1,a,");
    }
}
