//! `DEFAULT_POLICY` (`src/core/types/policy.ts`), in its key order, which is the order the
//! policy's JSON keeps. The loader starts from `UNSET_EXITS`, the defaults with both daemon exits
//! unset; `settle::with_exits` puts back the defaults the file does not set.

use squeal_json::{Object, Value, array, object};

/// `UNSET_EXITS` (`policy.ts`): the defaults with both daemon exits `NaN`, which no JSON value
/// is, so the settled policy tells a bound the file sets (spec 026 D2.2).
pub(crate) fn unset_exits() -> Object {
    with_exits(Value::Real(f64::NAN), Value::Real(f64::NAN))
}

fn with_exits(idle: Value, unused: Value) -> Object {
    let empty: Vec<Value> = Vec::new();
    let policy = object! {
        "interrupt" => object! { "onRegression" => true },
        "stop" => object! {
            "blockOnKnownFailures" => false,
            "requireFullSuite" => false,
            "waitMs" => 0,
            "requireSlowSuite" => false,
            "slowWaitMs" => 120_000,
            "maxHolds" => 1,
        },
        "checks" => empty.clone(),
        "testCommand" => object! { "denyWhenCurrent" => false },
        "baseline" => object! { "onStart" => "lookup-only" },
        "inputs" => empty.clone(),
        "runtimeFiles" => empty.clone(),
        "observe" => object! { "runtimeInputs" => true },
        "env" => object! { "allowlist" => empty.clone() },
        "runner" => object! {
            "tierSize" => 4,
            "backlogTierSize" => 200,
            "timeoutMs" => 600_000,
            "hostIdleMinutes" => Value::Null,
            "nice" => 10,
        },
        "nodeTest" => empty.clone(),
        "pytest" => empty.clone(),
        "jest" => empty.clone(),
        "containers" => Object::new(),
        "vitest" => object! { "excludeProjects" => empty.clone(), "exclude" => empty.clone() },
        "slow" => object! {
            "include" => empty.clone(),
            "maxWorkers" => 2,
            "maxLoadPerCpu" => 1,
            "maxDeferMs" => 600_000,
            "maxParallel" => 4,
            "rank" => "tokens",
            "trigger" => "continuous",
            "quietMs" => 3_000,
        },
        "delivery" => object! { "uncoveredEdits" => true },
        "daemon" => object! { "idleExitMinutes" => idle, "unusedExitMinutes" => unused },
        "store" => object! { "retentionDays" => 7, "maxSizeMb" => Value::Null },
        "complexity" => object! {
            "enabled" => true,
            "threshold" => 20,
            "include" => array!["**/*.{ts,tsx,mts,cts,js,jsx,mjs,cjs,py}"],
            "exclude" => array!["**/dist/**", "**/build/**", "**/vendor/**", "**/*.min.js"],
            "maxFileBytes" => 524_288,
            "blocking" => false,
        },
        "coverage" => object! {
            "enabled" => true,
            "untested" => true,
            "exclude" => empty.clone(),
            "children" => false,
        },
        "crap" => object! { "enabled" => true, "threshold" => 30 },
        "lint" => object! {
            "enabled" => false,
            "include" => array!["**"],
            "exclude" => empty.clone(),
            "blocking" => false,
            "tools" => array!["eslint", "oxlint"],
        },
        "gate" => object! { "groups" => Value::Null },
        "ci" => object! { "proof" => object! { "ignore" => empty.clone() } },
        "shared" => object! {
            "ref" => Value::Null,
            "lookAgain" => object! { "everySeconds" => 30, "forSeconds" => 600 },
        },
        "node" => "project",
        "requires" => object! { "commands" => empty.clone() },
        "remote" => object! {
            "allowed" => true,
            "needsRepository" => empty.clone(),
            "alwaysLocal" => empty,
            "ignoredInputs" => "here",
            "setup" => Value::Null,
        },
    };
    match policy {
        Value::Object(policy) => policy,
        _ => unreachable!("object! builds an object"),
    }
}
