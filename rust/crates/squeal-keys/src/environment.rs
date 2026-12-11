//! The environment hash of one runner project in one worktree and the
//! descriptor of its parts (`keys/environment-hash.ts`,
//! `keys/environment-descriptor.ts`).

use crate::digest::sha256_text;
use crate::js::{compare_utf16, sorted_unique};
use squeal_json::{JsString, Object, Value, array, object, to_string};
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
    /// One hash per top-level field of the resolved config, sorted by name. A name is a
    /// JavaScript string: `JSON.parse` keeps a lone surrogate in a key.
    pub config: Vec<(JsString, String)>,
    pub files: Vec<HashedFile>,
    pub ci: bool,
    pub browser: bool,
}

impl EnvironmentDescriptor {
    /// The descriptor as TypeScript stores it, in its key order.
    pub fn to_json(&self) -> Value {
        // `Object.fromEntries` puts array-index names first, as `Object` does.
        let config: Object = self.config.iter().cloned().collect();
        object! {
            "keyFormat" => self.key_format,
            "project" => &self.project,
            "runnerName" => &self.runner_name,
            "runnerVersion" => &self.runner_version,
            "adapterVersion" => &self.adapter_version,
            "nodeVersion" => &self.node_version,
            "platform" => &self.platform,
            "arch" => &self.arch,
            "installedDependencies" => &self.installed_dependencies,
            "env" => object! { "names" => &self.env_names, "hash" => &self.env_hash },
            "config" => config,
            "files" => &self.files,
            "ci" => self.ci,
            "browser" => self.browser,
        }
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
    let mut fields: Vec<(JsString, String)> = config
        .iter()
        .map(|(name, value)| (name.clone(), config_field_hash(value)))
        .collect();
    // `JsString` orders by UTF-16 code units, as `compare` does.
    fields.sort_by(|(a, _), (b, _)| a.cmp(b));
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
        env_hash: sha256_text(&to_string(&Value::from(&env))),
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

/// The hash a descriptor holds for a config field resolved to `value`: sha256 of its
/// `JSON.stringify`, which escapes a lone surrogate, so the hashed text is always UTF-8.
pub fn config_field_hash(value: &Value) -> String {
    sha256_text(&to_string(value))
}

/// The resolved config as an object (`JSON.parse`, lone surrogates and all); text that is no
/// JSON object is one field, [`WHOLE_CONFIG`].
fn config_object(resolved_config: &str) -> Object {
    match squeal_json::parse(resolved_config) {
        Ok(Value::Object(object)) => object,
        _ => Object::from_iter([(WHOLE_CONFIG, resolved_config)]),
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
    let encoded = array![
        ENVIRONMENT_ENCODING,
        format,
        &core.node_version,
        &core.platform,
        &core.arch,
        &core.installed_dependencies,
        sorted_env(&core.env),
        &runner.project,
        &runner.runner_name,
        &runner.runner_version,
        &runner.adapter_version,
        &runner.resolved_config,
        files,
    ];
    sha256_text(&to_string(&encoded))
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

    /// Review wave 1 B2: a config whose argument holds a lone surrogate keeps its fields.
    /// TypeScript's `environmentRecord` with this runner, an empty core of `v26.13.0`, `linux`,
    /// `x64` and `none`, at format 21 (`tsx`, Node 26.13 and 22.19, the same output).
    #[test]
    fn a_lone_surrogate_in_the_config_keeps_its_fields() {
        let core = CoreEnvironment {
            node_version: "v26.13.0".into(),
            platform: "linux".into(),
            arch: "x64".into(),
            installed_dependencies: "none".into(),
            env: vec![],
        };
        let runner = RunnerEnvironment {
            project: "app".into(),
            runner_name: "node:test".into(),
            runner_version: "26.13.0".into(),
            adapter_version: "1".into(),
            resolved_config: r#"{"argv":["\ud800"]}"#.into(),
            files: vec![],
        };
        let record = environment_record(&core, &runner, |_| None, false, 21).unwrap();
        assert_eq!(
            record.descriptor.config,
            [(
                "argv".into(),
                "69119aac5ce42bc93c1667db0454297ffaa342c431efa2dfdf48af101c035106".to_owned()
            )]
        );
        assert_eq!(
            record.hash,
            "b58c0b8dff4ad45d88cd608410fa6b828635819277fe121b406ee28a2da65688"
        );
        assert!(!record.descriptor.browser);
    }
}
