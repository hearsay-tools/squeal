//! The adapter version each runner's results are keyed with, here once. A
//! raise in TypeScript drops the results saved before it, so it has to reach
//! CI too: `record` stamps these, and `select` and `--carry` take no others.
use squeal_json::Value;
use squeal_keys::environment::config_field_hash;

pub const VITEST: &str = "5";
/// Vitest under the recorder: `<VITEST>+observe.<RECORDER>`.
pub const OBSERVED_VITEST: &str = "5+observe.11";
pub const NODE_TEST: &str = "15";
pub const JEST: &str = "1";
pub const PYTEST: &str = "4";
/// Jest keys the recorder as a config field, not in its adapter version.
const RECORDER: &str = "11";

/// 032-1185: these exports do not say which Vitest tests use import.meta.glob.
/// Neither select nor carry can trust those passes, even at the same commit.
pub(crate) fn missing_listings(bundle: &Value, descriptor: &Value) -> bool {
    descriptor["runnerName"] == "vitest"
        && bundle["header"]["squealVersion"]
            .as_str()
            .and_then(|v| v.strip_prefix("0.2.0-beta."))
            .and_then(|n| n.parse::<u32>().ok())
            .is_some_and(|n| n <= 255)
}

/// Whether this Squeal could have keyed a result under `descriptor`. False
/// for a missing descriptor and a runner it does not know: those files run.
pub(crate) fn current(descriptor: &Value) -> bool {
    let version = descriptor["adapterVersion"].as_str().unwrap_or_default();
    match descriptor["runnerName"].as_str() {
        Some("vitest") => [VITEST, OBSERVED_VITEST].contains(&version),
        Some("node-test") => version == NODE_TEST,
        Some("jest") => {
            let recorder = &descriptor["config"]["recorder"];
            version == JEST
                && (recorder.is_null() || *recorder == config_field_hash(&RECORDER.into()).as_str())
        }
        Some("pytest") => version == PYTEST,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use squeal_json::object;

    fn named(source: &str, name: &str) -> String {
        let (_, rest) = source
            .split_once(&format!("export const {name} = \""))
            .unwrap();
        rest.split_once('"').unwrap().0.to_owned()
    }

    #[test]
    fn versions_are_those_of_the_adapters_and_the_recorder() {
        macro_rules! source {
            ($path:literal) => {
                include_str!(concat!("../../../../src/runners/", $path))
            };
        }
        let vitest = named(source!("vitest/version.ts"), "VITEST_ADAPTER_VERSION");
        let recorder = named(source!("observe/runtime.ts"), "RECORDER_VERSION");
        assert_eq!(VITEST, vitest);
        assert_eq!(OBSERVED_VITEST, format!("{vitest}+observe.{recorder}"));
        assert_eq!(RECORDER, recorder);
        for (here, file, name) in [
            (
                NODE_TEST,
                source!("node-test/version.ts"),
                "NODE_TEST_ADAPTER_VERSION",
            ),
            (JEST, source!("jest/version.ts"), "JEST_ADAPTER_VERSION"),
            (
                PYTEST,
                source!("pytest/version.ts"),
                "PYTEST_ADAPTER_VERSION",
            ),
        ] {
            assert_eq!(here, named(file, name), "{name}");
        }
    }

    #[test]
    fn only_a_version_this_squeal_keys_with_is_current() {
        let keyed = |runner: &str, version: &str| {
            current(&object! {"runnerName"=>runner,"adapterVersion"=>version})
        };
        for (runner, version, expected) in [
            ("vitest", VITEST, true),
            ("vitest", OBSERVED_VITEST, true),
            ("vitest", "3", false),
            ("vitest", "3+observe.7", false),
            ("vitest", "4", false),
            ("vitest", "4+observe.10", false),
            ("vitest", NODE_TEST, false),
            ("node-test", NODE_TEST, true),
            ("node-test", "12", false),
            ("node-test", "14", false),
            ("jest", JEST, true),
            ("pytest", PYTEST, true),
            ("pytest", "3", false),
            ("future", "1", false),
        ] {
            assert_eq!(keyed(runner, version), expected, "{runner} {version}");
        }
        assert!(!current(&Value::Null));
        assert!(!current(&object! {"runnerName"=>"vitest"}));
        let jest = |recorder: &str| {
            current(&object! {"runnerName"=>"jest","adapterVersion"=>JEST,
            "config"=>object! {"recorder"=>config_field_hash(&recorder.into())}})
        };
        assert!(jest(RECORDER));
        assert!(!jest("10"));
    }
}
