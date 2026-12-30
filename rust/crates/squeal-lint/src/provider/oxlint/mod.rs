//! Native oxlint provider (017 D11). One process per operation and one cache per root.
mod cache;
mod configs;
mod discover;
pub mod output;
mod provider;
mod run;
mod spawn;

use super::*;
use crate::pass::source;
use configs::ConfigSet;
pub use configs::{is_oxlint_config_input, strip_jsonc};
pub use discover::{OxlintInstall, discover_oxlint};
use squeal_json::Value;
use squeal_keys::{files::blob_hash, js::sorted_unique};
use std::{
    ffi::{OsStr, OsString},
    fs,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

pub const OXLINT_PROVIDER_VERSION: i64 = 1;
pub const KEYED_ENV: [&str; 1] = ["OXLINT_TSGOLINT_PATH"];
pub const VITE_PLUS_OFF: &str = "oxlint in Vite+ mode is not supported yet";

/// Supplied per worktree. The provider never changes process cwd, env or TMPDIR.
pub struct OxlintOptions {
    pub root: PathBuf,
    pub live_pid: LivePid,
    pub node: PathBuf,
    pub env: BTreeMap<OsString, OsString>,
    pub temp: PathBuf,
    pub guard: Duration,
}
impl OxlintOptions {
    pub fn new(
        root: impl Into<PathBuf>,
        node: impl Into<PathBuf>,
        env: BTreeMap<OsString, OsString>,
        temp: impl Into<PathBuf>,
    ) -> Self {
        Self {
            root: root.into(),
            live_pid: LivePid::default(),
            node: node.into(),
            env,
            temp: temp.into(),
            guard: Duration::from_secs(5),
        }
    }
}
#[derive(Clone)]
struct Ready {
    install: OxlintInstall,
    configs: ConfigSet,
    declaration: LintDeclaration,
}
pub struct OxlintProvider {
    options: OxlintOptions,
    format: ObjectFormat,
    cache: cache::Cache,
    ready: Option<Arc<Ready>>,
    environment: LintEnvironment,
    off: Option<LintOff>,
    failures: Vec<Instant>,
    trial: bool,
    /// What the JS side looked up without a read when it last linted.
    asked: std::collections::HashSet<String>,
}
fn strings(value: &Value) -> impl Iterator<Item = &str> {
    value
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
}
fn disk(root: &Path, path: &str, format: ObjectFormat) -> Result<String, LintOff> {
    source::read(root, path)
        .map(|b| blob_hash(&b, format))
        .map_err(|_| source::unavailable(path))
}
fn likely(path: &str) -> bool {
    path.rsplit_once('.').is_some_and(|(stem, ext)| {
        !stem.ends_with(".d")
            && matches!(
                ext,
                "js" | "jsx" | "ts" | "tsx" | "cjs" | "mjs" | "cts" | "mts"
            )
    })
}
impl OxlintProvider {
    pub fn new(options: OxlintOptions) -> Self {
        Self {
            options,
            format: ObjectFormat::Sha1,
            cache: Default::default(),
            ready: None,
            environment: Default::default(),
            off: None,
            failures: vec![],
            trial: false,
            asked: Default::default(),
        }
    }
    fn format_name(&self) -> &'static str {
        match self.format {
            ObjectFormat::Sha1 => "sha1",
            ObjectFormat::Sha256 => "sha256",
        }
    }
    fn strike(&mut self, reason: &str, now: Instant) -> Result<(), LintOff> {
        if self.trial {
            return Ok(());
        }
        self.failures
            .retain(|at| now.duration_since(*at) < Duration::from_secs(600));
        self.failures.push(now);
        if self.failures.len() < 3 {
            return Ok(());
        }
        let e = LintOff {
            off: format!("the oxlint run failed 3 times; {reason}"),
        };
        self.off = Some(e.clone());
        self.ready = None;
        Err(e)
    }
    fn ready(&self) -> Result<Arc<Ready>, LintOff> {
        self.ready.clone().ok_or_else(|| {
            self.off.clone().unwrap_or_else(|| LintOff {
                off: "the oxlint provider is not open".into(),
            })
        })
    }
    fn prepare(&mut self, paths: &[&str]) -> Result<Arc<Ready>, LintOff> {
        if let Some(ready) = &mut self.ready {
            Arc::make_mut(ready).configs.record(paths);
        }
        let ready = self.ready()?;
        ready
            .configs
            .verify(&self.options.root, self.format, paths)?;
        Ok(ready)
    }
    fn load(&mut self) -> Result<Arc<Ready>, LintOff> {
        self.ready = None;
        let ready = self
            .read_configs()
            .inspect_err(|e| self.off = Some(e.clone()))?;
        let ready = Arc::new(ready);
        self.ready = Some(ready.clone());
        Ok(ready)
    }
    fn read_configs(&mut self) -> Result<Ready, LintOff> {
        let install = discover_oxlint(&self.options.root)?;
        if self.options.env.contains_key(OsStr::new("VP_VERSION")) {
            return Err(LintOff {
                off: VITE_PLUS_OFF.into(),
            });
        }
        let mut configs = ConfigSet::scan(&self.options, self.format)?;
        let mut held = self.configure(&install, &mut configs)?;
        configs.hold(&mut held);
        let declaration = LintDeclaration {
            tool: LintTool::Oxlint,
            tool_version: install.version.clone(),
            provider_version: OXLINT_PROVIDER_VERSION,
            config_files: configs.files.clone(),
        };
        let env = KEYED_ENV
            .iter()
            .filter_map(|&key| {
                Some((
                    key.to_owned(),
                    self.options
                        .env
                        .get(OsStr::new(key))?
                        .to_string_lossy()
                        .into_owned(),
                ))
            })
            .collect();
        self.environment = LintEnvironment {
            closure: configs.closure.clone(),
            packages: vec!["oxlint".into()],
            held,
            env,
            ..Default::default()
        };
        Ok(Ready {
            install,
            configs,
            declaration,
        })
    }
    fn report(
        &mut self,
        ready: &Ready,
        results: BTreeMap<String, LintFileResult>,
        mut held: BTreeMap<String, LintHeld>,
    ) -> LintRunReport {
        self.environment.closure =
            sorted_unique(self.environment.closure.iter().chain(held.keys()));
        ready.configs.hold(&mut held);
        self.environment.held = held;
        LintRunReport {
            environment: self.environment.clone(),
            results,
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exactly_ten_minutes_ages_out_a_failure() {
        let mut ox = OxlintProvider::new(OxlintOptions::new("/", "node", BTreeMap::new(), "/"));
        let start = Instant::now();
        let later = start + Duration::from_secs(600);
        ox.strike("bad", start).unwrap();
        ox.strike("bad", start + Duration::from_secs(1)).unwrap();
        ox.strike("bad", later).unwrap();
        assert!(ox.strike("bad", later).is_err());
    }
}
