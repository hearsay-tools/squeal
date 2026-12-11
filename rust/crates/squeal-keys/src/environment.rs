//! The environment hash of one runner project in one worktree and the
//! descriptor of its parts (`keys/environment-hash.ts`,
//! `keys/environment-descriptor.ts`).

use crate::digest::sha256_text;
use crate::js::{compare_utf16, sorted_unique};
use crate::json::{self, js_key_order, stringify};
use serde_json::{Map, Value, json};
use std::fmt;

/// Raised when the encoding below changes, so old keys never collide with new ones.
pub const ENVIRONMENT_ENCODING: &str = "squeal-environment/1";

/// The key format this port writes (`KEY_FORMAT_VERSION`).
pub const KEY_FORMAT_VERSION: i64 = 21;

/// The config field name of a resolved config that is not a JSON object.
pub const WHOLE_CONFIG: &str = "(config)";

/// What every runner project of a worktree shares. Node's names, not Rust's:
/// `platform` is `darwin` and `arch` is `x64` or `arm64`.
#[derive(Clone, Debug, Default)]
pub struct CoreEnvironment {
    /// `process.version`, `v24.21.0`.
    pub node_version: String,
    pub platform: String,
    pub arch: String,
    /// The installed-dependency fingerprint; `none` without an install.
    pub installed_dependencies: String,
    /// The allow-listed variables that are set, in any order; an empty value is kept.
    pub env: Vec<(String, String)>,
}

/// What one runner project adds.
#[derive(Clone, Debug, Default)]
pub struct RunnerEnvironment {
    pub project: String,
    pub runner_name: String,
    pub runner_version: String,
    pub adapter_version: String,
    pub resolved_config: String,
    /// Config and setup files, in any order, repeats allowed.
    pub files: Vec<String>,
}

/// A runner file the caller never hashed: TypeScript throws rather than key it as absent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnhashedRunnerFile {
    pub project: String,
    pub path: String,
}

impl fmt::Display for UnhashedRunnerFile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "squeal: environment of project \"{}\": runner file \"{}\" has not been hashed",
            self.project, self.path
        )
    }
}

impl std::error::Error for UnhashedRunnerFile {}

/// A runner file with its hash, `None` for an absent file.
pub type HashedFile = (String, Option<String>);

/// The environment hash at key format `format`. `hash_of` answers `None` for
/// a path it never hashed, `Some(None)` for an absent file.
pub fn environment_hash(
    core: &CoreEnvironment,
    runner: &RunnerEnvironment,
    hash_of: impl FnMut(&str) -> Option<Option<String>>,
    format: i64,
) -> Result<String, UnhashedRunnerFile> {
    Ok(encode(
        format,
        core,
        runner,
        &runner_files(runner, hash_of)?,
    ))
}

/// An environment hash with the descriptor of its parts (spec 018 D1).
#[derive(Clone, Debug, PartialEq)]
pub struct EnvironmentRecord {
    pub hash: String,
    pub descriptor: EnvironmentDescriptor,
}

/// The parts of one environment hash. It holds no variable's value and no
/// config field's value, only their hashes.
#[derive(Clone, Debug, PartialEq)]
pub struct EnvironmentDescriptor {
    pub key_format: i64,
    pub project: String,
    pub runner_name: String,
    pub runner_version: String,
    pub adapter_version: String,
    pub node_version: String,
    pub platform: String,
    pub arch: String,
    pub installed_dependencies: String,
    /// The set variables' names, sorted.
    pub env_names: Vec<String>,
    /// sha256 over the sorted `[name, value]` pairs.
    pub env_hash: String,
    /// One hash per top-level field of the resolved config, sorted by name.
    pub config: Vec<(String, String)>,
    pub files: Vec<HashedFile>,
    pub ci: bool,
    pub browser: bool,
}

impl EnvironmentDescriptor {
    /// The descriptor as TypeScript stores it, in its key order.
    pub fn to_json(&self) -> Value {
        let config: Map<String, Value> = self
            .config
            .iter()
            .map(|(name, hash)| (name.clone(), json!(hash)))
            .collect();
        json!({
            "keyFormat": self.key_format,
            "project": self.project,
            "runnerName": self.runner_name,
            "runnerVersion": self.runner_version,
            "adapterVersion": self.adapter_version,
            "nodeVersion": self.node_version,
            "platform": self.platform,
            "arch": self.arch,
            "installedDependencies": self.installed_dependencies,
            "env": { "names": self.env_names, "hash": self.env_hash },
            // `Object.fromEntries` puts array-index names first.
            "config": js_key_order(Value::Object(config)),
            "files": self.files,
            "ci": self.ci,
            "browser": self.browser,
        })
    }
}

/// `environment_hash` and its descriptor from one reading of the runner
/// files. `ci` enters the descriptor only.
pub fn environment_record(
    core: &CoreEnvironment,
    runner: &RunnerEnvironment,
    hash_of: impl FnMut(&str) -> Option<Option<String>>,
    ci: bool,
    format: i64,
) -> Result<EnvironmentRecord, UnhashedRunnerFile> {
    let files = runner_files(runner, hash_of)?;
    let env = sorted_env(&core.env);
    let config = config_object(&runner.resolved_config);
    let browser = config
        .get("browser")
        .and_then(Value::as_object)
        .and_then(|b| b.get("enabled"))
        .is_some_and(|enabled| *enabled == Value::Bool(true));
    let mut fields: Vec<(String, String)> = config
        .iter()
        .map(|(name, value)| (name.clone(), config_field_hash(value)))
        .collect();
    fields.sort_by(|(a, _), (b, _)| compare_utf16(a, b));
    let descriptor = EnvironmentDescriptor {
        key_format: format,
        project: runner.project.clone(),
        runner_name: runner.runner_name.clone(),
        runner_version: runner.runner_version.clone(),
        adapter_version: runner.adapter_version.clone(),
        node_version: core.node_version.clone(),
        platform: core.platform.clone(),
        arch: core.arch.clone(),
        installed_dependencies: core.installed_dependencies.clone(),
        env_names: env.iter().map(|(name, _)| name.clone()).collect(),
        env_hash: sha256_text(&stringify(&json!(env))),
        config: fields,
        files: files.clone(),
        ci,
        browser,
    };
    Ok(EnvironmentRecord {
        hash: encode(format, core, runner, &files),
        descriptor,
    })
}

/// The hash a descriptor holds for a config field resolved to `value`.
pub fn config_field_hash(value: &Value) -> String {
    sha256_text(&stringify(value))
}

/// The resolved config as an object; anything but a JSON object is one field, [`WHOLE_CONFIG`].
fn config_object(resolved_config: &str) -> Map<String, Value> {
    match json::parse(resolved_config) {
        Some(Value::Object(map)) => map,
        _ => Map::from_iter([(WHOLE_CONFIG.to_owned(), json!(resolved_config))]),
    }
}

fn sorted_env(env: &[(String, String)]) -> Vec<(String, String)> {
    let mut sorted = env.to_vec();
    sorted.sort_by(|(a, _), (b, _)| compare_utf16(a, b));
    sorted
}

/// The runner files, unique and sorted, each with its hash.
fn runner_files(
    runner: &RunnerEnvironment,
    mut hash_of: impl FnMut(&str) -> Option<Option<String>>,
) -> Result<Vec<HashedFile>, UnhashedRunnerFile> {
    sorted_unique(&runner.files)
        .into_iter()
        .map(|path| match hash_of(&path) {
            Some(hash) => Ok((path, hash)),
            None => Err(UnhashedRunnerFile {
                project: runner.project.clone(),
                path,
            }),
        })
        .collect()
}

fn encode(
    format: i64,
    core: &CoreEnvironment,
    runner: &RunnerEnvironment,
    files: &[HashedFile],
) -> String {
    let encoded = json!([
        ENVIRONMENT_ENCODING,
        format,
        core.node_version,
        core.platform,
        core.arch,
        core.installed_dependencies,
        sorted_env(&core.env),
        runner.project,
        runner.runner_name,
        runner.runner_version,
        runner.adapter_version,
        runner.resolved_config,
        files,
    ]);
    sha256_text(&stringify(&encoded))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_unhashed_runner_file_is_an_error_naming_it() {
        let runner = RunnerEnvironment {
            project: "app".into(),
            files: vec!["a.ts".into()],
            ..RunnerEnvironment::default()
        };
        let error = environment_hash(&CoreEnvironment::default(), &runner, |_| None, 21);
        assert_eq!(
            error.unwrap_err().to_string(),
            "squeal: environment of project \"app\": runner file \"a.ts\" has not been hashed"
        );
    }

    #[test]
    fn a_config_that_is_no_object_is_one_field() {
        let runner = RunnerEnvironment {
            resolved_config: "[1]".into(),
            ..Default::default()
        };
        let record =
            environment_record(&CoreEnvironment::default(), &runner, |_| None, false, 21).unwrap();
        assert_eq!(record.descriptor.config[0].0, WHOLE_CONFIG);
        assert!(!record.descriptor.browser);
    }
}
