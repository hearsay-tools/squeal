//! The typed keys `squeal code` reads (`complexity.enabled`, `complexity.threshold`,
//! `complexity.maxFileBytes`, `coverage.enabled`), taken from the settled policy
//! ([`crate::LoadedPolicy`]): a section that is no object, or a key whose value breaks its rule,
//! keeps the default; unknown keys are ignored.

use squeal_json::{Object, Value};

use crate::{ConfigFile, LoadedPolicy};

/// `complexity`, as far as `squeal code` reads it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ComplexityPolicy {
    pub enabled: bool,
    /// A positive integer as JavaScript holds it: a double, so `1e21` is one.
    pub threshold: f64,
    /// A positive integer, in bytes.
    pub max_file_bytes: f64,
}

/// `coverage`, as far as `squeal code` reads it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CoveragePolicy {
    pub enabled: bool,
}

/// The policy keys of Slice 1a, defaults applied.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Policy {
    pub complexity: ComplexityPolicy,
    pub coverage: CoveragePolicy,
}

impl Default for Policy {
    /// `DEFAULT_POLICY` (`src/core/types/policy.ts`).
    fn default() -> Self {
        Self {
            complexity: ComplexityPolicy {
                enabled: true,
                threshold: 20.0,
                max_file_bytes: 524_288.0,
            },
            coverage: CoveragePolicy { enabled: true },
        }
    }
}

impl Policy {
    /// The policy `file` sets: the defaults, with each key the file gives that keeps its rule.
    pub fn of(file: &ConfigFile) -> Self {
        Self::from_settled(&LoadedPolicy::of(file).policy)
    }

    /// The four keys of a settled policy, whose values have kept their rules.
    pub fn from_settled(settled: &Object) -> Self {
        let mut policy = Self::default();
        let key = |section: &str, key: &str| settled.get(section).and_then(|s| s.get(key));
        if let Some(enabled) = key("complexity", "enabled").and_then(Value::as_bool) {
            policy.complexity.enabled = enabled;
        }
        if let Some(threshold) = key("complexity", "threshold").and_then(crate::text::number) {
            policy.complexity.threshold = threshold;
        }
        if let Some(bytes) = key("complexity", "maxFileBytes").and_then(crate::text::number) {
            policy.complexity.max_file_bytes = bytes;
        }
        if let Some(enabled) = key("coverage", "enabled").and_then(Value::as_bool) {
            policy.coverage.enabled = enabled;
        }
        policy
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(text: &str) -> Policy {
        Policy::of(&match squeal_json::parse(text).unwrap() {
            Value::Object(object) => ConfigFile::Object(object),
            other => ConfigFile::NotObject(other),
        })
    }

    #[test]
    fn a_missing_or_unusable_file_is_the_defaults() {
        for file in [
            ConfigFile::Missing,
            ConfigFile::Unreadable("Error: EACCES".into()),
            ConfigFile::NotJson("x".into()),
        ] {
            assert_eq!(Policy::of(&file), Policy::default());
        }
        assert_eq!(of("[1]"), Policy::default());
        assert_eq!(of("{}"), Policy::default());
    }

    #[test]
    fn each_key_that_keeps_its_rule_applies() {
        let p = of(
            r#"{"complexity":{"enabled":false,"threshold":12,"maxFileBytes":2048},"coverage":{"enabled":false}}"#,
        );
        assert!(!p.complexity.enabled && !p.coverage.enabled);
        assert_eq!(
            (p.complexity.threshold, p.complexity.max_file_bytes),
            (12.0, 2048.0)
        );
        // `20.0` is the integer 20 to JavaScript, `1e21` an integer too.
        assert_eq!(
            of(r#"{"complexity":{"threshold":20.0}}"#)
                .complexity
                .threshold,
            20.0
        );
        assert_eq!(
            of(r#"{"complexity":{"threshold":1e21}}"#)
                .complexity
                .threshold,
            1e21
        );
    }

    #[test]
    fn a_bad_value_keeps_its_default_and_the_other_keys_apply() {
        let p = of(
            r#"{"complexity":{"enabled":"yes","threshold":2.5,"maxFileBytes":0,"include":7},"coverage":3}"#,
        );
        assert_eq!(p, Policy::default());
        let p = of(r#"{"complexity":{"threshold":-1,"enabled":false},"unknown":1}"#);
        assert_eq!(p.complexity.threshold, 20.0);
        assert!(!p.complexity.enabled);
        // A repeated key is its last value, as `JSON.parse` keeps it.
        assert_eq!(
            of(r#"{"complexity":{"threshold":5,"threshold":6}}"#)
                .complexity
                .threshold,
            6.0
        );
    }

    #[test]
    fn reads_the_file_at_the_root() {
        let dir = std::env::temp_dir().join(format!("squeal-policy-unit-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(crate::read_config(&dir), ConfigFile::Missing);
        std::fs::write(
            dir.join(crate::POLICY_FILE),
            "{\"complexity\":{\"threshold\":7}}",
        )
        .unwrap();
        assert_eq!(crate::read_policy(&dir).complexity.threshold, 7.0);
        std::fs::write(dir.join(crate::POLICY_FILE), "{,").unwrap();
        assert!(matches!(crate::read_config(&dir), ConfigFile::NotJson(_)));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
